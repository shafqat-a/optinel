use crate::Row;
use std::{collections::HashMap, time::Instant};

struct Sample {
    name: String,
    rx: u64,
    tx: u64,
    rates: Option<(u64, u64)>,
}

#[derive(Default)]
pub struct Traffic {
    instant: Option<Instant>,
    counters: HashMap<String, Sample>,
}
impl Traffic {
    pub fn update(&mut self, rows: &[Row], now: Instant) {
        let elapsed = self
            .instant
            .replace(now)
            .and_then(|t| now.checked_duration_since(t))
            .map(|d| d.as_secs_f64())
            .filter(|dt| *dt > 0.);
        self.counters = rows
            .iter()
            .filter_map(|row| {
                let id = row.get(".id");
                let name = row.get("name");
                let rx = row.number("rx-byte")?;
                let tx = row.number("tx-byte")?;
                let rates = self
                    .counters
                    .get(id)
                    .filter(|s| s.name == name)
                    .and_then(|old| {
                        let dt = elapsed?;
                        let bps = |n: u64| (n as f64 * 8. / dt).round() as u64;
                        Some((bps(rx.checked_sub(old.rx)?), bps(tx.checked_sub(old.tx)?)))
                    });
                (!id.is_empty()).then(|| {
                    (
                        id.into(),
                        Sample {
                            name: name.into(),
                            rx,
                            tx,
                            rates,
                        },
                    )
                })
            })
            .collect();
    }

    pub fn rate(&self, id: &str) -> Option<(u64, u64)> {
        self.counters.get(id)?.rates
    }
}
