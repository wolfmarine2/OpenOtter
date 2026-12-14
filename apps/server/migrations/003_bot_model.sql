-- Empty keeps following the deployment's default model.
ALTER TABLE bots ADD COLUMN model TEXT NOT NULL DEFAULT '';
