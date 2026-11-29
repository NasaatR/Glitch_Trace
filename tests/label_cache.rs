use glitchtrace::{core::LabelRaster, label_cache::LabelCache};
use std::sync::Arc;
fn raster(n: usize) -> Result<LabelRaster, ()> {
    Ok(LabelRaster {
        width: n,
        height: 1,
        alpha: vec![255; n],
    })
}
#[test]
fn repeated_labels_reuse_immutable_masks_and_settings_clones_share_them() {
    let mut c = LabelCache::default();
    let mut made = 0;
    let first = c
        .get_or_try_insert("Привет", 1., || {
            made += 1;
            raster(20)
        })
        .unwrap();
    for _ in 0..100 {
        let hit = c
            .get_or_try_insert("Привет", 1., || {
                made += 1;
                raster(20)
            })
            .unwrap();
        assert!(Arc::ptr_eq(&first, &hit));
    }
    assert_eq!(made, 1);
    let s = glitchtrace::core::Settings {
        custom_label: Some(Arc::clone(&first)),
        ..Default::default()
    };
    assert!(Arc::ptr_eq(
        s.custom_label.as_ref().unwrap(),
        s.clone().custom_label.as_ref().unwrap()
    ));
    let different = c.get_or_try_insert("Привет", 2., || raster(40)).unwrap();
    assert!(!Arc::ptr_eq(&first, &different));
}
#[test]
fn lru_entry_and_byte_limits_evict_without_invalidating_inflight_frames() {
    let mut c = LabelCache::with_limits(2, 12);
    let a = c.get_or_try_insert("a", 1., || raster(3)).unwrap();
    c.get_or_try_insert("b", 1., || raster(3)).unwrap();
    c.get_or_try_insert("a", 1., || -> Result<LabelRaster, ()> {
        panic!("cache miss")
    })
    .unwrap();
    c.get_or_try_insert("c", 1., || raster(3)).unwrap();
    let mut missed = false;
    c.get_or_try_insert("b", 1., || {
        missed = true;
        raster(3)
    })
    .unwrap();
    assert!(missed);
    assert_eq!(a.alpha, vec![255; 3]);
    c.get_or_try_insert("large", 1., || raster(100)).unwrap();
    let mut uncached = false;
    c.get_or_try_insert("large", 1., || {
        uncached = true;
        raster(100)
    })
    .unwrap();
    assert!(uncached);
    let mut bytes = LabelCache::with_limits(8, 8);
    bytes.get_or_try_insert("a", 1., || raster(5)).unwrap();
    bytes.get_or_try_insert("b", 1., || raster(5)).unwrap();
    let mut evicted = false;
    bytes
        .get_or_try_insert("a", 1., || {
            evicted = true;
            raster(5)
        })
        .unwrap();
    assert!(evicted);
}
#[test]
fn failed_rasterization_is_not_cached_and_preserves_other_entries() {
    let mut c = LabelCache::default();
    let a = c.get_or_try_insert("ok", 1., || raster(3)).unwrap();
    assert!(
        c.get_or_try_insert("bad", 1., || Err::<LabelRaster, _>(()))
            .is_err()
    );
    let same = c
        .get_or_try_insert("ok", 1., || -> Result<LabelRaster, ()> {
            panic!("existing mask lost")
        })
        .unwrap();
    assert!(Arc::ptr_eq(&a, &same));
    assert!(c.get_or_try_insert("bad", 1., || raster(3)).is_ok());
}
#[test]
fn font_weight_and_alignment_keys_do_not_reuse_the_wrong_mask() {
    use glitchtrace::{core::LabelRaster, label_cache::LabelCache};
    let mut cache = LabelCache::default();
    let a = cache
        .get_or_try_insert_styled("X", 1., 0, || {
            Ok::<_, ()>(LabelRaster {
                width: 1,
                height: 1,
                alpha: vec![255],
            })
        })
        .unwrap();
    let b = cache
        .get_or_try_insert_styled("X", 1., 5, || {
            Ok::<_, ()>(LabelRaster {
                width: 1,
                height: 1,
                alpha: vec![128],
            })
        })
        .unwrap();
    assert_ne!(a.alpha, b.alpha);
    let reused = cache
        .get_or_try_insert_styled("X", 1., 5, || Err::<LabelRaster, _>(()))
        .unwrap();
    assert!(std::sync::Arc::ptr_eq(&b, &reused));
}
