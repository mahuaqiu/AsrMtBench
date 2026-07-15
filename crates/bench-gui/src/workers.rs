//! 后台评测与报告写出（Task 8 实现）。

#![allow(dead_code)]

/// 工作线程与 UI 之间的消息（占位，完整枚举见 Task 8）。
#[derive(Debug)]
pub enum WorkerMessage {
    Progress(String),
    Failed(String),
    Cancelled,
}
