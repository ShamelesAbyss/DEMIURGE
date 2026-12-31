#![forbid(unsafe_code)]
//! Host-only PROMETHEUS bake. No SDF tracing or authoring crate in Android.
use eidolith::worldforge::overdrive::EcoPatch;
use eidolith_prometheus::{
    argus::measure_silhouette_quality,
    daedalus::ForestSpec,
    flora::{FloraEnv, TreeSpecies, generate_tree},
    iconograph::{BakeConfig, PaletteKind, bake_ortho},
    math::Vec3,
    png::ImageRgba,
};
use std::{fs, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .ok_or("pass a bake output directory")?,
    );
    fs::create_dir_all(&out)?;
    for (variant, seed, age, moisture, nutrients) in [
        ("aether_lantern_young", 5719, 0.47, 570, 650),
        ("aether_lantern_mature", 9113, 0.90, 860, 810),
    ] {
        let patch = EcoPatch {
            patch_id: 1,
            moisture,
            light: 720,
            nutrients,
            canopy: 610,
            biomass: 850,
            dormant: false,
            last_tick: 0,
        };
        let env = FloraEnv::from_eco_patch(&patch, age, Vec3::new(0.04, 0.0, 0.0), Vec3::Y);
        let species = TreeSpecies::AbyssalMycelium;
        let cfg = BakeConfig {
            width: 124,
            height: 124,
            supersample: 2,
            eye: Vec3::new(1.8, 2.5, 6.4),
            target: Vec3::new(0.0, 1.65, 0.0),
            world_width: 4.8,
            world_height: 4.8,
            key_color: [0.93, 1.08, 1.17],
            ambient_sky: [0.20, 0.25, 0.42],
            ambient_ground: [0.10, 0.13, 0.17],
            rim_color: [0.26, 0.91, 0.75],
            palette: PaletteKind::Sanctuary,
            glow_enabled: true,
            ..BakeConfig::default()
        };
        let tree = generate_tree(species, seed, env);
        let baked = bake_ortho(&tree, &cfg);
        let qa = measure_silhouette_quality(&baked.sprite);
        let [x0, y0, x1, y1] = qa.bounding_box;
        if !qa.pass || x0 == 0 || y0 == 0 || x1 == 123 || y1 == 123 {
            return Err(format!("{variant}: clipped or invalid sprite: {qa:?}").into());
        }
        // Put the silhouette at the foot of its square so runtime sorting uses
        // a stable ground anchor. Preserve scale and straight alpha.
        let mut sprite = ImageRgba::new(124, 124, [0; 4]);
        for y in y0..=y1 {
            for x in 0..124 {
                sprite.set(x, y + 123 - y1, baked.sprite.get(x, y));
            }
        }
        sprite.write_png(&out.join(format!("{variant}.png")))?;
        let spec = ForestSpec {
            species: species.name(),
            seed,
            age,
            moisture: env.moisture,
            light: env.light,
            nutrients: env.nutrients,
            sprite_size: 124,
            palette: "Sanctuary",
        };
        fs::write(out.join(format!("{variant}.json")), spec.to_json())?;
        println!("{variant}: {qa:?}");
    }
    Ok(())
}
