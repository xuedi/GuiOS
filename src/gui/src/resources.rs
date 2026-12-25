//! How busy the machine is, now and in the last seconds.

use std::time::Instant;

use crate::graph::Graph;
use crate::icons::{self, Icon};
use crate::listing::short;

/// Network traffic below this many bytes per second does not fill the graph.
const QUIET: f32 = 10_240.0;

/// What was used since the last measurement.
pub struct Usage {
    /// From 0.0 to 1.0.
    pub cpu: f32,
    /// How long the graphics card worked for GuiOS, from 0.0 to 1.0. Nothing if the CPU draws.
    pub gpu: Option<f32>,
    pub memory: Memory,
    /// Nothing without a network card.
    pub network: Option<Traffic>,
}

/// In bytes. `used` includes the kernel and its caches.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Memory {
    pub used: u64,
    pub total: u64,
}

/// In bytes per second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Traffic {
    pub received: f32,
    pub sent: f32,
}

/// One part of the sidebar.
pub struct Section<'a> {
    pub icon: Icon,
    pub label: &'static str,
    /// Such as "12%".
    pub value: String,
    pub graph: &'a Graph,
    /// The value that fills the graph.
    pub full: f32,
}

pub struct Resources {
    cpu: Graph,
    gpu: Graph,
    memory: Graph,
    /// How much memory there is, in bytes.
    total: f32,
    received: Graph,
    sent: Graph,
}

impl Resources {
    pub fn new(now: Instant) -> Self {
        let graph = || Graph::new(now);
        Self {
            cpu: graph(),
            gpu: graph(),
            memory: graph(),
            total: 1.0,
            received: graph(),
            sent: graph(),
        }
    }

    /// Whether it is time to `add` the next measurement.
    pub fn is_due(&self, now: Instant) -> bool {
        self.cpu.is_due(now)
    }

    pub fn add(&mut self, now: Instant, usage: &Usage) {
        self.cpu.add(now, Some(usage.cpu));
        self.gpu.add(now, usage.gpu);
        self.memory.add(now, Some(usage.memory.used as f32));
        self.total = usage.memory.total as f32;
        self.received.add(now, usage.network.map(|traffic| traffic.received));
        self.sent.add(now, usage.network.map(|traffic| traffic.sent));
    }

    /// From top to bottom.
    pub fn sections(&self) -> [Section<'_>; 5] {
        let share =
            |icon, label, graph| Section { icon, label, value: percent(graph), graph, full: 1.0 };
        // The same for both, so that they can be compared.
        let full = self.received.highest().max(self.sent.highest()).max(QUIET);
        let traffic =
            |icon, label, graph| Section { icon, label, value: speed(graph), graph, full };
        [
            share(icons::CPU, "CPU", &self.cpu),
            share(icons::GPU, "GPU", &self.gpu),
            Section {
                icon: icons::MEMORY,
                label: "Memory",
                value: size(&self.memory),
                graph: &self.memory,
                full: self.total,
            },
            traffic(icons::RECEIVED, "Network in", &self.received),
            traffic(icons::SENT, "Network out", &self.sent),
        ]
    }
}

fn percent(graph: &Graph) -> String {
    graph.recent().map_or("none".into(), |usage| format!("{:.0}%", usage * 100.0))
}

fn size(graph: &Graph) -> String {
    graph.recent().map_or("none".into(), |bytes| format!("{}B", short(bytes as u64)))
}

fn speed(graph: &Graph) -> String {
    graph.recent().map_or("none".into(), |bytes| format!("{}B/s", short(bytes as u64)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(resources: &Resources) -> [String; 5] {
        resources.sections().map(|section| section.value)
    }

    #[test]
    fn values_are_easy_to_read() {
        let now = Instant::now();
        let memory = Memory { used: 300 << 20, total: 1 << 30 };
        let mut resources = Resources::new(now);
        assert_eq!(values(&resources), ["none"; 5]);
        resources.add(now, &Usage { cpu: 0.124, gpu: None, memory, network: None });
        assert_eq!(values(&resources), ["12%", "none", "300MiB", "none", "none"]);

        let mut resources = Resources::new(now);
        let network = Some(Traffic { received: 2_097_152.0, sent: 500.0 });
        resources.add(now, &Usage { cpu: 1.0, gpu: Some(0.0), memory, network });
        assert_eq!(values(&resources), ["100%", "0%", "300MiB", "2,0MiB/s", "500B/s"]);
        let full = resources.sections().map(|section| section.full);
        assert_eq!(full, [1.0, 1.0, 1_073_741_824.0, 2_097_152.0, 2_097_152.0]);
    }
}
