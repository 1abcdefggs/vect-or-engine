//! mix_rows and row_vectors on a small space whose sums can be worked out by hand.
use vect_engine_core::mix::Mix;
use vect_engine_core::vectors::{Fingerprint, Query, SearchOpts, SpaceInfo};
use vect_engine_core::{Engine, EngineError};

fn info(dim: usize) -> SpaceInfo {
    serde_json::from_value(serde_json::json!({
        "space": "s", "model": {"id": "m", "revision": "r1"}, "dimensions": dim,
        "storageDtype": "float32", "normalize": true, "metric": "cosine"
    }))
    .unwrap()
}

fn refs(names: &[&str]) -> Vec<String> {
    names.iter().map(|s| s.to_string()).collect()
}

/// Rows a, b, c, d: the three axes and the first axis turned round.
fn engine() -> Engine {
    let data = vec![1., 0., 0., 0., 1., 0., 0., 0., 1., -1., 0., 0.];
    let mut e = Engine::new();
    e.add_space(info(3), refs(&["a", "b", "c", "d"]), data)
        .unwrap();
    e
}

fn rows(e: &Engine, names: &[&str]) -> Vec<Option<Vec<f32>>> {
    e.row_vectors("s", &refs(names)).unwrap()
}

fn assert_row(got: &Option<Vec<f32>>, want: [f64; 3]) {
    let len = want.iter().map(|x| x * x).sum::<f64>().sqrt();
    let got = got.as_ref().expect("a row");
    for (g, w) in got.iter().zip(want) {
        assert!((f64::from(*g) - w / len).abs() < 1e-6, "{got:?} {want:?}");
    }
}

fn mix<'a>(start: &'a [u32], to: &'a [u32], weight: &'a [f32]) -> Mix<'a> {
    Mix { start, to, weight }
}

#[test]
fn sums_read_the_old_rows_and_untouched_rows_stay() {
    let mut e = engine();
    // a = 0.4 a + 0.6 b, b = a (the old one), c has no entries, d is not listed
    let n = e
        .mix_rows(
            "s",
            &refs(&["a", "b", "c"]),
            mix(&[0, 2, 3, 3], &[0, 1, 0], &[0.4, 0.6, 2.0]),
        )
        .unwrap();
    assert_eq!(n, 2);
    let got = rows(&e, &["a", "b", "c", "d", "none"]);
    assert_row(&got[0], [0.4, 0.6, 0.]);
    assert_row(&got[1], [1., 0., 0.]);
    assert_row(&got[2], [0., 0., 1.]);
    assert_row(&got[3], [-1., 0., 0.]);
    assert_eq!(got[4], None);
}

#[test]
fn a_ref_without_a_row_is_skipped_as_target_and_gives_its_weight_as_source() {
    let mut e = engine();
    // a = 0.3 b + 0.7 missing (so 0.7 a); the missing ref has entries of its own
    let n = e
        .mix_rows(
            "s",
            &refs(&["a", "b", "x"]),
            mix(&[0, 2, 2, 3], &[1, 2, 0], &[0.3, 0.7, 1.0]),
        )
        .unwrap();
    assert_eq!(n, 1);
    assert_row(&rows(&e, &["a"])[0], [0.7, 0.3, 0.]);
}

#[test]
fn a_sum_of_length_0_keeps_the_old_row_and_huge_weights_do_not_overflow() {
    let mut e = engine();
    // a = a + d = 0; b = 0 x c; c = MAX a + MAX b
    let n = e
        .mix_rows(
            "s",
            &refs(&["a", "d", "b", "c"]),
            mix(
                &[0, 2, 2, 3, 5],
                &[0, 1, 3, 0, 2],
                &[1., 1., 0., f32::MAX, f32::MAX],
            ),
        )
        .unwrap();
    assert_eq!(n, 1);
    let got = rows(&e, &["a", "b", "c"]);
    assert_row(&got[0], [1., 0., 0.]);
    assert_row(&got[1], [0., 1., 0.]);
    assert_row(&got[2], [1., 1., 0.]);
}

#[test]
fn every_refusal_leaves_the_space_as_it_was() {
    let ab = refs(&["a", "b"]);
    let twice = refs(&["a", "a"]);
    let cases: [(&str, &[String], Mix); 10] = [
        ("start too short", &ab, mix(&[0, 1], &[1], &[1.])),
        ("start not at 0", &ab, mix(&[1, 1, 1], &[1], &[1.])),
        ("start descends", &ab, mix(&[0, 1, 0], &[], &[])),
        ("start ends early", &ab, mix(&[0, 0, 0], &[1], &[1.])),
        ("start ends late", &ab, mix(&[0, 1, 2], &[1], &[1.])),
        ("lengths differ", &ab, mix(&[0, 1, 1], &[1], &[1., 1.])),
        ("index outside refs", &ab, mix(&[0, 1, 1], &[2], &[1.])),
        ("negative weight", &ab, mix(&[0, 1, 1], &[1], &[-1.])),
        ("weight not finite", &ab, mix(&[0, 1, 1], &[1], &[f32::NAN])),
        ("same ref twice", &twice, mix(&[0, 1, 1], &[1], &[1.])),
    ];
    let mut e = engine();
    let before = rows(&e, &["a", "b", "c", "d"]);
    for (name, list, m) in cases {
        let error = e.mix_rows("s", list, m).unwrap_err();
        assert_eq!(error.code(), "InvalidArg", "{name}");
        assert_eq!(rows(&e, &["a", "b", "c", "d"]), before, "{name}");
    }
    assert_eq!(
        e.mix_rows("none", &ab, mix(&[0, 0, 0], &[], &[])),
        Err(EngineError::SpaceNotFound("none".into()))
    );
}

fn best(e: &Engine) -> String {
    let fingerprint = Fingerprint {
        revision: "r1".into(),
        pooling: String::new(),
        normalize: true,
        metric: "cosine".into(),
        prefix: String::new(),
        dim: 3,
        dtype: String::new(),
    };
    let query = Query {
        fingerprint: &fingerprint,
        vectors: &[vec![0., 1., 0.]],
    };
    let opts = SearchOpts {
        top_k: 1,
        refs: &[],
    };
    e.search_space("s", &query, &opts).unwrap()[0].hits[0]
        .reference
        .clone()
}

#[test]
fn searches_see_the_old_rows_until_the_swap_and_a_replaced_space_refuses_it() {
    let mut e = engine();
    let swap_b = (refs(&["b", "c"]), mix(&[0, 1, 1], &[1], &[1.]));
    let (ticket, base) = e.space("s").unwrap();
    let (next, _) = base.mixed(&swap_b.0, swap_b.1).unwrap();
    assert_eq!(best(&e), "b"); // made, not yet put in
    e.replace_space(ticket, &base, next.clone()).unwrap();
    assert_eq!(best(&e), "a"); // b now equals c, so all are at 0 and the first row wins

    // the base is no longer the space of the engine
    assert_eq!(
        e.replace_space(ticket, &base, next),
        Err(EngineError::PackageChanged)
    );

    // a package opened in between: the ticket is old
    let (ticket, base) = e.space("s").unwrap();
    let fixture =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sample-package");
    e.open_package(&fixture).unwrap();
    assert_eq!(
        e.replace_space(ticket, &base, (*base).clone()),
        Err(EngineError::PackageChanged)
    );
}

#[test]
fn the_result_does_not_depend_on_the_number_of_threads() {
    const N: usize = 3_000;
    const DIM: usize = 16;
    let names: Vec<String> = (0..N).map(|i| format!("s{i}")).collect();
    let mut data: Vec<f32> = (0..N * DIM)
        .map(|i| ((i * 7_919 % 1_009) as f32 / 1_009.0) - 0.5)
        .collect();
    for row in data.chunks_mut(DIM) {
        let len = row.iter().map(|x| x * x).sum::<f32>().sqrt();
        row.iter_mut().for_each(|x| *x /= len);
    }
    let start: Vec<u32> = (0..=N as u32).map(|i| i * 3).collect();
    let to: Vec<u32> = (0..N * 3).map(|k| (k * 31 % N) as u32).collect();
    let weight: Vec<f32> = (0..N * 3).map(|k| (k % 5) as f32 * 0.1).collect();
    let run = |threads| {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap();
        pool.install(|| {
            let mut e = Engine::new();
            e.add_space(info(DIM), names.clone(), data.clone()).unwrap();
            e.mix_rows("s", &names, mix(&start, &to, &weight)).unwrap();
            e.row_vectors("s", &names).unwrap()
        })
    };
    assert_eq!(run(1), run(4));
}
