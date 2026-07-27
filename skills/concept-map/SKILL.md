---
name: concept-map
description: 从真实文献构建可追溯的科学概念关系图
public: true
version: 1
tags: [概念图, concept-map, mechanism, relationship, mermaid]
allowed_tools: [search_mcp_tools, use_mcp_tool]
---

# 概念图工作流

用于把基因、通路、表型、疾病、药物或实验现象之间的关系组织成可追溯结构。

## 工作步骤

1. 定义中心问题、节点类型和关系词；关系应是有方向、可判断的陈述，如“激活”“抑制”“相关”“预测”。
2. 用 `search_mcp_tools` 找到文献与专业数据库，再用 `use_mcp_tool` 为关键节点和边逐一取证。
3. 区分数据库注释、实验观察和推断关系。冲突关系并列保留，不强行合并。
4. 只纳入与中心问题有解释价值且有来源的节点；对证据不足的边使用“假设”或“待验证”标签。

## 来源规则

- 每条关键边都必须关联工具实际返回的 DOI、PMID、PMCID、数据库 URL 或稳定记录 ID。
- 不得用模型记忆补造来源。若只能验证节点而不能验证关系，应把关系标为未证实。
- 记录数据库和检索日期，说明覆盖与命名歧义。

## 输出

先给 Markdown 层级概念表，再给内联 Mermaid 文本块，最后列“边—证据标识符”对应表和不确定关系。Mermaid 仅作为回答文本，不创建图片或文件。
