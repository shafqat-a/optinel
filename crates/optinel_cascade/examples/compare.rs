//! Paired, single-threaded record timings. No vault files or CLI arguments.
#[path = "compare/baseline.rs"]
mod baseline;
use optinel_cascade::{Error, Key, OVERHEAD, open, seal};
use std::{hint::black_box, time::Instant};
use zeroize::Zeroizing;

const TRIALS: usize = 100;
const WARMUP: usize = 20;
const SIZES: [usize; 4] = [32, 1024, 4096, 1024 * 1024];
const AAD: &[u8; 32] = b"optinel/synthetic/vault/entry/01";

#[derive(Clone, Copy)]
enum Algorithm {
    Gcm,
    Cascade,
}

impl Algorithm {
    fn name(self) -> &'static str {
        match self {
            Self::Gcm => "AES-256-GCM",
            Self::Cascade => "cascade-v1",
        }
    }

    fn overhead(self) -> usize {
        match self {
            Self::Gcm => baseline::OVERHEAD,
            Self::Cascade => OVERHEAD,
        }
    }
}

struct Sample {
    alg: Algorithm,
    size: usize,
    wire: usize,
    seal_ns: u128,
    open_ns: u128,
}

fn measure(alg: Algorithm, key: &Key, clear: &[u8]) -> Result<Sample, Error> {
    let encrypt = match alg {
        Algorithm::Gcm => baseline::seal,
        Algorithm::Cascade => seal,
    };
    let decrypt = match alg {
        Algorithm::Gcm => baseline::open,
        Algorithm::Cascade => open,
    };
    let now = Instant::now();
    let record = encrypt(black_box(key), black_box(clear), AAD)?;
    let seal_ns = now.elapsed().as_nanos();

    let now = Instant::now();
    let decoded = decrypt(black_box(key), black_box(&record), AAD)?;
    let open_ns = now.elapsed().as_nanos();

    // Validation and dropping the caller-owned result happen outside the timer.
    assert!(black_box(decoded.as_slice()) == clear);
    assert_eq!(record.len(), clear.len() + alg.overhead());
    Ok(Sample {
        alg,
        size: clear.len(),
        wire: record.len(),
        seal_ns,
        open_ns,
    })
}

fn main() -> Result<(), Error> {
    let mut gcm = Zeroizing::new([0u8; 32]);
    let mut cascade = Zeroizing::new([0u8; 32]);
    getrandom::fill(&mut *gcm).map_err(|_| Error::Randomness)?;
    getrandom::fill(&mut *cascade).map_err(|_| Error::Randomness)?;
    let mut rows = Vec::with_capacity(SIZES.len() * TRIALS * 2);
    for size in SIZES {
        let mut input = Zeroizing::new(vec![0u8; size]);
        getrandom::fill(&mut input).map_err(|_| Error::Randomness)?;
        let mut pair = [(Algorithm::Gcm, &*gcm), (Algorithm::Cascade, &*cascade)];
        for i in 0..WARMUP + TRIALS {
            for (position, (alg, key)) in pair.iter().enumerate() {
                let sample = measure(*alg, key, &input)?;
                if i >= WARMUP {
                    rows.push((i - WARMUP + 1, position + 1, sample));
                }
            }
            pair.swap(0, 1);
        }
    }
    println!("algorithm,payload_bytes,aad_bytes,iteration,order,wire_bytes,seal_ns,open_ns");
    for (trial, pos, s) in rows {
        println!(
            "{},{},{},{trial},{pos},{},{},{}",
            s.alg.name(),
            s.size,
            AAD.len(),
            s.wire,
            s.seal_ns,
            s.open_ns
        );
    }
    Ok(())
}
