use demiurge_quench_chamber::{Action, Chamber, LavaCharge, SIDE, MAX_ACTIONS};
use eidolith::worldforge::cosmogenesis::materials::CosmoMatter;
use std::{env, process::ExitCode};

fn main() -> ExitCode {
    let mut chamber = Chamber::new();
    for (i, input) in env::args().skip(1).enumerate() {
        if i == MAX_ACTIONS {
            eprintln!("At most {MAX_ACTIONS} actions are allowed.");
            return ExitCode::FAILURE;
        }
        let action = match input.as_str() {
            "water" => Action::PourWater,
            "lava-low" => Action::PourLava(LavaCharge::Low),
            "lava-full" => Action::PourLava(LavaCharge::Full),
            "step" => Action::Step,
            _ => {
                eprintln!("Actions: water, lava-low, lava-full, step");
                return ExitCode::FAILURE;
            }
        };
        match chamber.apply(action) {
            Err(err) => {
                eprintln!("Action {} ({input}) rejected: {err:?}", i + 1);
                return ExitCode::FAILURE;
            }
            Ok(Some(stats)) => println!("Step {}: {} reaction(s), {} fluid transfer(s)",
                chamber.steps(), stats.reactions, stats.fluid_transfers),
            Ok(None) => {}
        }
    }
    for row in chamber.contents().chunks_exact(SIDE) {
        let line: String = row.iter().map(|cell| match cell.matter {
            CosmoMatter::Air => '.',
            CosmoMatter::Stone if cell.is_protected() => '#',
            CosmoMatter::Stone => 'R',
            CosmoMatter::Obsidian => 'O',
            CosmoMatter::Water => '~',
            CosmoMatter::Lava => 'L',
            CosmoMatter::Steam => '^',
            _ => '?',
        }).collect();
        println!("{line}");
    }
    println!("# protected wall / hearth | R stone | O obsidian | ^ steam | ~ water | L lava");
    ExitCode::SUCCESS
}
