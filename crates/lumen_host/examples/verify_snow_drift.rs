use demiurge_lumen_host::{climate_view,world_frame::WorldView};
use std::{fs,path::PathBuf};

unsafe extern "C" { fn dm_make_world_atlas(out:*mut u8,len:i32)->i32; }

fn main() {
    let out=PathBuf::from(std::env::args_os().nth(1).expect("output directory"));
    fs::create_dir(&out).unwrap();
    let mut atlas=vec![0;448*420*4];
    assert_eq!(unsafe{dm_make_world_atlas(atlas.as_mut_ptr(),atlas.len() as i32)},1);
    fs::write(out.join("atlas.rgba"),atlas).unwrap();

    // Find a naturally snowy patch on the shipped default seed. This
    // sample is machine-selected from the real map, not hand-painted.
    let seed=4507;
    let mut best=(0,0,0,0);
    for y in (20..480).step_by(23) {
        for x in (20..480).step_by(23) {
            let mut tiles=[0;12*8];
            assert!(climate_view::project(seed,x,y,12,8,&mut tiles));
            let n=tiles.iter().filter(|&&t|t==39).count();
            let mountains = tiles.iter().filter(|&&t| t == 38).count();
            let score = if (48..=83).contains(&n) { n + 2 * mountains + 100 } else { n };
            if score > best.0 { best=(score,n,x,y); }
        }
    }
    let (_,snow,x,y)=best;
    assert!(snow >= 20);
    let mut natural = [0; 96];
    assert!(climate_view::project(seed,x,y,12,8,&mut natural));
    let mut w=WorldView::new(seed);
    const WIDTH:i32=800;
    const HEIGHT:i32=560;
    let pitch=w.frame(WIDTH,HEIGHT).unwrap().viewport.tile_pitch;
    w.pan((255.5-f32::from(x+6))*pitch,(255.5-f32::from(y+4))*pitch,WIDTH,HEIGHT).unwrap();
    let mut rows=String::new();
    {
        let f=w.frame(WIDTH,HEIGHT).unwrap();
        let v=f.viewport;
        for ty in y..y+8 {
            for tx in x..x+12 {
                let id=f.terrain_ids[usize::from(ty-v.offset_y)*usize::from(v.cols)+usize::from(tx-v.offset_x)];
                let semantic = natural[usize::from(ty-y) * 12 + usize::from(tx-x)];
                if semantic == 39 {
                    assert!(matches!(id, 39 | 107..=109));
                } else {
                    assert!(!matches!(id, 39 | 107..=109));
                }
                rows.push_str(&format!("{id} "));
            }
            rows.push('\n');
        }
    }
    fs::write(out.join("native-view-ids.txt"),rows).unwrap();
    fs::write(out.join("sample.txt"),format!("seed {seed}; world origin [{x},{y}]; 12x8 natural excerpt\n")).unwrap();
}
