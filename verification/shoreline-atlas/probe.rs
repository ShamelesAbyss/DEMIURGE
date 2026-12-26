use demiurge_lumen_host::{climate_view,world_frame::WorldView};
use std::{fs,path::PathBuf};

unsafe extern "C" { fn dm_make_world_atlas(out:*mut u8,len:i32)->i32; }

fn main() {
    let out=PathBuf::from(std::env::args_os().nth(1).expect("output directory"));
    fs::create_dir(&out).unwrap();
    let mut atlas=vec![0;448*420*4];
    assert_eq!(unsafe{dm_make_world_atlas(atlas.as_mut_ptr(),atlas.len() as i32)},1);
    fs::write(out.join("atlas.rgba"),atlas).unwrap();

    // Choose a fixed natural shallow–sand coastline by scanning seed 4507.
    // Selection is verification only; no art or seed hack enters the game.
    let seed=4507;
    let mut best=(0,0,0);
    for y in (12..480).step_by(13) {
        for x in (12..480).step_by(13) {
            let mut tiles=[0;16*10];
            assert!(climate_view::project(seed,x,y,16,10,&mut tiles));
            let n=(1..9).flat_map(|j|(1..15).map(move |i|j*16+i))
                .filter(|&i|tiles[i]==34 && [i-1,i+1,i-16,i+16].into_iter().any(|j|tiles[j]==33))
                .count();
            if n>best.0 { best=(n,x,y); }
        }
    }
    let (_,x,y)=best;
    let mut w=WorldView::new(seed);
    const WIDTH:i32=800;
    const HEIGHT:i32=560;
    let pitch=w.frame(WIDTH,HEIGHT).unwrap().viewport.tile_pitch;
    w.pan((255.5-f32::from(x+8))*pitch,(255.5-f32::from(y+5))*pitch,WIDTH,HEIGHT).unwrap();
    let mut rows=String::new();
    {
        let f=w.frame(WIDTH,HEIGHT).unwrap();
        let v=f.viewport;
        for ty in y..y+10 {
            for tx in x..x+16 {
                let id=f.terrain_ids[usize::from(ty-v.offset_y)*usize::from(v.cols)+usize::from(tx-v.offset_x)];
                rows.push_str(&format!("{id} "));
            }
            rows.push('\n');
        }
    }
    fs::write(out.join("native-view-ids.txt"),rows).unwrap();
    fs::write(out.join("sample.txt"),format!("seed {seed}; world origin [{x},{y}]; 16x10 natural excerpt\n")).unwrap();
}
