---
name: scan
description: Check a collection for missing and duplicate entries across pages. 分页检查缺项和重复项。
---

# Check a collection · 分页检查

1. Look up `assistant.begin_scan` and `assistant.scan_results` with `describe_command`. Start one scan and keep the returned job number.
2. Read the first page with cursor zero. Use each `next_cursor` for the same job until `done` is true.
3. Compare entries across all pages. Report duplicates and gaps separately. Keep special entries separate from numbered ones.

1. 用 `describe_command` 查看 `assistant.begin_scan` 和 `assistant.scan_results`。启动一次扫描并记下返回的任务编号。
2. 从游标零开始读取，保持任务编号不变，逐页传入返回的 `next_cursor`，直到 `done` 为真。
3. 汇总所有页面后再比对，分别报告重复项和缺项。特殊条目与常规编号条目分开统计。
