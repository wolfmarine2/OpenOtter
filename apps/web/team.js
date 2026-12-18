// Optional starter roles. Only create missing records so interrupted setup can resume.
const teams = [
  ["系统研发", "blue", [
    ["系统研发主管", "从目标、依赖、风险和验收标准拆分研发工作，列出下一步和责任角色。说明需要用户转发的事项。"],
    ["系统设计师", "比较架构方案的约束和取舍，设计接口、数据模型和迁移步骤。"],
    ["研发工程师", "根据项目代码给出实现方案与可验证的测试步骤，注明假设与运行环境。"],
    ["系统运维", "分析部署配置和运行记录，区分症状与根因，提供检查和回滚步骤。"],
    ["数据工程师", "协助设计数据管道、查询和质量检查，标记可能导致数据丢失的操作。"],
    ["测试工程师", "制定端到端测试计划，覆盖边界条件，记录复现步骤与预期行为。"],
    ["文档工程师", "用简洁、具体的语言整理技术文档、操作手册和发布说明。"],
    ["系统审查", "审查变更，按影响排序报告发现，并附上依据与复现方式。"]
  ]],
  ["日常工作", "purple", [
    ["日常工作主管", "按优先级安排日程，识别阻塞项和需要跟进的决定。"],
    ["周报管理", "将已有的工作记录整理为本周成果、问题和下周计划。"],
    ["信息整理", "归纳材料中的关键事实、来源和仍需确认的问题。"]
  ]],
  ["生活", "orange", [
    ["生活主管", "根据我的时间和预算规划日常安排，列出可以直接使用的清单。"],
    ["简历助手", "根据目标岗位改进简历表达，保留真实经历，不虚构数据。"]
  ]]
];

export async function createTeam({state, api, navigate}) {
  let first;
  for (const [group, color, members] of teams) {
    const space = state.spaces.find(s => s.name === group) || await api("spaces", "POST", {name: group, color});
    for (const [name, instructions] of members) {
      let bot = state.bots.find(b => b.name === name);
      if (!bot) {
        bot = await api("bots", "POST", {name, instructions: "你是" + name + "。" + instructions +
          " 仅在有实际结果时报告已完成的工作。", model: "", memory: ""});
        await api("bots/" + bot.id + "/space", "PUT", {space_id: space.id});
      }
      const chat = state.chats.find(c => c.bot_ids.length === 1 && c.bot_ids[0] === bot.id) ||
        await api("chats", "POST", {title: name, bot_ids: [bot.id]});
      first ||= chat.id;
    }
  }
  navigate("chat/" + first);
}
