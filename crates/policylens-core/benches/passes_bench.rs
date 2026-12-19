//! Criterion benches for the static passes: the hot loop is sentence
//! splitting plus lexicon scanning over section text (ADR-0004 family 1).
#![allow(missing_docs)]

use criterion::{criterion_group, criterion_main, Criterion};
use policylens_core::{split_sentences, tag_modality};

const SECTION_TEXT: &str = "This policy applies to all employees. Managers must respond promptly \
     to any report of misconduct and review the circumstances within 5 business days. \
     The Chief Compliance Officer may waive violations at their sole discretion.";

fn bench_split_and_tag(c: &mut Criterion) {
    c.bench_function("split_sentences_100x", |b| {
        b.iter(|| {
            for _ in 0..100 {
                let _ = split_sentences(SECTION_TEXT);
            }
        });
    });
    c.bench_function("tag_modality_1000x", |b| {
        b.iter(|| {
            for sentence in split_sentences(SECTION_TEXT) {
                let _ = tag_modality(sentence);
            }
        });
    });
}

criterion_group!(benches, bench_split_and_tag);
criterion_main!(benches);
