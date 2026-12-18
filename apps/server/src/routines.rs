//! Manual and scheduled runs share the same atomic reservation. Deadlines advance
//! before calling a model so a restart cannot replay an entire backlog.
use crate::{
    AppState, Auth, Error, Result, bots,
    db::{changed, rows},
    now, ok, validate,
};
use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, post, put},
};
use openotter_protocol::{Bot, Routine, Run};
use rusqlite::{Connection, Row, TransactionBehavior, params};
use serde::Deserialize;
use serde_json::Value;
use std::time::Duration;
use tokio::task::JoinSet;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/routines", get(list).post(create))
        .route("/api/routines/{id}", put(update).delete(remove))
        .route("/api/routines/{id}/run", post(run))
        .route("/api/routines/{id}/runs", get(history))
}

fn read(row: &Row<'_>) -> rusqlite::Result<Routine> {
    Ok(Routine {
        id: row.get(0)?,
        bot_id: row.get(1)?,
        name: row.get(2)?,
        prompt: row.get(3)?,
        interval_minutes: row.get(4)?,
        enabled: row.get(5)?,
        next_run: row.get(6)?,
    })
}

fn read_run(row: &Row<'_>) -> rusqlite::Result<Run> {
    Ok(Run {
        id: row.get(0)?,
        routine_id: row.get(1)?,
        status: row.get(2)?,
        output: row.get(3)?,
        created_at: row.get(4)?,
    })
}

fn find(db: &Connection, owner: i64, id: i64) -> Result<Routine> {
    Ok(db.query_row(
        "SELECT id,bot_id,name,prompt,interval_minutes,enabled,next_run
        FROM routines WHERE owner_id=? AND id=?",
        [owner, id],
        read,
    )?)
}

async fn list(auth: Auth, State(state): State<AppState>) -> Result<Json<Vec<Routine>>> {
    state
        .db(move |db| {
            rows(
                db,
                "SELECT id,bot_id,name,prompt,interval_minutes,enabled,next_run
         FROM routines WHERE owner_id=? ORDER BY id DESC",
                [auth.user.id],
                read,
            )
        })
        .await
        .map(Json)
}

#[derive(Deserialize)]
struct Input {
    bot_id: i64,
    name: String,
    prompt: String,
    interval_minutes: i64,
    enabled: bool,
}

async fn create(
    auth: Auth,
    State(state): State<AppState>,
    Json(input): Json<Input>,
) -> Result<Json<Routine>> {
    save(state, auth.user.id, None, input).await
}

async fn update(
    auth: Auth,
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(input): Json<Input>,
) -> Result<Json<Routine>> {
    save(state, auth.user.id, Some(id), input).await
}

async fn save(state: AppState, owner: i64, id: Option<i64>, input: Input) -> Result<Json<Routine>> {
    validate(&input.name, "任务名称", 100)?;
    validate(&input.prompt, "提示词", 8000)?;
    if !(1..=525600).contains(&input.interval_minutes) {
        return Err(Error::bad("执行间隔必须为 1 至 525600 分钟"));
    }
    state.db(move |db| {
        let tx = db.transaction()?;
        bots::find(&tx, owner, input.bot_id)?;
        let next = now() + input.interval_minutes * 60;
        let id = match id {
            Some(id) => {
                changed(tx.execute("UPDATE routines SET bot_id=?, name=?, prompt=?, interval_minutes=?,
                    enabled=?, next_run=? WHERE owner_id=? AND id=?",
                    params![input.bot_id, input.name.trim(), input.prompt, input.interval_minutes, input.enabled, next, owner, id])?)?;
                id
            }
            None => {
                tx.execute("INSERT INTO routines(owner_id,bot_id,name,prompt,interval_minutes,enabled,next_run)
                    VALUES(?,?,?,?,?,?,?)", params![owner, input.bot_id, input.name.trim(), input.prompt,
                        input.interval_minutes, input.enabled, next])?;
                tx.last_insert_rowid()
            }
        };
        let item = find(&tx, owner, id)?;
        tx.commit()?;
        Ok(Json(item))
    }).await
}

async fn remove(
    auth: Auth,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>> {
    state
        .db(move |db| {
            changed(db.execute(
                "DELETE FROM routines WHERE owner_id=? AND id=?",
                [auth.user.id, id],
            )?)?;
            Ok(ok())
        })
        .await
}

async fn history(
    auth: Auth,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Vec<Run>>> {
    state
        .db(move |db| {
            find(db, auth.user.id, id)?;
            rows(
                db,
                "SELECT id,routine_id,status,output,created_at FROM runs
            WHERE routine_id=? ORDER BY id DESC LIMIT 100",
                [id],
                read_run,
            )
            .map(Json)
        })
        .await
}

struct Job {
    run_id: i64,
    bot: Bot,
    reference: String,
    prompt: String,
}

fn reserve(db: &mut Connection, owner: i64, id: i64, automatic: bool, time: i64) -> Result<Job> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let task = find(&tx, owner, id)?;
    let active: bool = tx.query_row("SELECT enabled FROM users WHERE id=?", [owner], |r| {
        r.get(0)
    })?;
    if !active {
        return Err(Error::unauthorized("账户已停用"));
    }
    if automatic {
        if !task.enabled || task.next_run > time {
            return Err(Error::conflict("未到执行时间"));
        }
        tx.execute(
            "UPDATE routines SET next_run=? WHERE id=?",
            [time + task.interval_minutes * 60, id],
        )?;
    }
    let count = tx.execute(
        "INSERT INTO runs(routine_id,status,output,created_at) VALUES(?,'running','',?)
        ON CONFLICT DO NOTHING",
        [id, time],
    )?;
    if count == 0 {
        return Err(Error::conflict("此任务正在执行"));
    }
    let (bot, reference) = crate::workspace::context(&tx, owner, task.bot_id)?;
    let job = Job {
        run_id: tx.last_insert_rowid(),
        bot,
        reference,
        prompt: task.prompt,
    };
    tx.commit()?;
    Ok(job)
}

async fn execute(state: AppState, owner: i64, id: i64, automatic: bool) -> Result<Run> {
    let job = state
        .db(move |db| reserve(db, owner, id, automatic, now()))
        .await?;
    let prompt = if state.model.info.demo {
        job.prompt
    } else {
        job.reference + &job.prompt
    };
    let (status, output) = match state.model.reply(&job.bot, &[], &prompt).await {
        Ok(answer) => ("success", answer),
        Err(err) => ("error", err.to_string()),
    };
    state
        .db(move |db| {
            Ok(db.query_row(
                "UPDATE runs SET status=?, output=? WHERE id=? AND status='running'
            RETURNING id,routine_id,status,output,created_at",
                params![status, output, job.run_id],
                read_run,
            )?)
        })
        .await
}

async fn run(auth: Auth, State(state): State<AppState>, Path(id): Path<i64>) -> Result<Json<Run>> {
    // Continue recording the outcome if the user navigates away.
    tokio::spawn(execute(state, auth.user.id, id, false))
        .await?
        .map(Json)
}

fn due(db: &mut Connection, time: i64) -> Result<Vec<(i64, i64)>> {
    db.execute(
        "UPDATE runs SET status='error', output='任务中断，请重新运行'
        WHERE status='running' AND created_at < ?",
        [time - 180],
    )?;
    rows(
        db,
        "SELECT r.owner_id,r.id FROM routines r JOIN users u ON u.id=r.owner_id
        WHERE u.enabled=1 AND r.enabled=1 AND r.next_run<=? AND NOT EXISTS
            (SELECT 1 FROM runs s WHERE s.routine_id=r.id AND s.status='running')
        ORDER BY r.next_run,r.id LIMIT 4",
        [time],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
}

pub async fn worker(state: AppState) {
    loop {
        match state.db(|db| due(db, now())).await {
            Ok(items) => {
                let mut jobs = JoinSet::new();
                for (owner, id) in items {
                    jobs.spawn(execute(state.clone(), owner, id, true));
                }
                while let Some(result) = jobs.join_next().await {
                    if let Err(err) = result.map_err(Error::from).and_then(|r| r) {
                        eprintln!("Routine: {err}");
                    }
                }
            }
            Err(err) => eprintln!("Scheduler: {err}"),
        }
        tokio::time::sleep(Duration::from_secs(5)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn due_runs_skip_missed_intervals_and_recover_after_crash() {
        let mut db = crate::db::open(std::path::Path::new(":memory:")).unwrap();
        db.execute_batch("
            INSERT INTO users(id,username,password_hash,role,created_at) VALUES(1,'owner','unused','user',0);
            INSERT INTO bots(id,owner_id,name,instructions,memory,created_at) VALUES(1,1,'a','b','',0);
            INSERT INTO routines(id,owner_id,bot_id,name,prompt,interval_minutes,enabled,next_run)
                VALUES(1,1,1,'job','hello',1,1,60);
        ").unwrap();
        assert!(due(&mut db, 59).unwrap().is_empty());
        assert_eq!(due(&mut db, 600).unwrap(), [(1, 1)]);
        reserve(&mut db, 1, 1, true, 600).unwrap();
        assert!(reserve(&mut db, 1, 1, false, 610).is_err());
        assert!(due(&mut db, 670).unwrap().is_empty());
        assert_eq!(find(&db, 1, 1).unwrap().next_run, 660);
        assert_eq!(due(&mut db, 781).unwrap(), [(1, 1)]);
        db.execute("UPDATE users SET enabled=0", []).unwrap();
        assert!(due(&mut db, 800).unwrap().is_empty());
        assert!(reserve(&mut db, 1, 1, true, 800).is_err());
    }
}
