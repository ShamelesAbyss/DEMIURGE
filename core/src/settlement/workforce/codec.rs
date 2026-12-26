//! Detached resident-workforce bytes; the game still reads and writes DME3.
//! DWF1 contains the unchanged DMC1 body plus a strictly bounded resident
//! roster. A caller must restore the accompanying SurfaceRegion separately.
use super::{Role, Resident, Workforce, WorkforceCheckpoint, WorkforceError, CAP, SETTLEMENT_CHECKPOINT_BYTES};
use crate::{surface_region::SurfaceRegion, terrain_edits::terrain_edit_snapshot::crc32};

const MAGIC: &[u8; 4] = b"DWF1";
const HEADER: usize = 16; // magic, count, three reserved bytes, next resident ID
const ENTRY: usize = 9; // resident ID and role
const CRC: usize = 4;
const ROSTER: usize = HEADER + SETTLEMENT_CHECKPOINT_BYTES;
pub const MAX_WORKFORCE_BYTES: usize = ROSTER + CAP * ENTRY + CRC;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkforceBytesError {
    Envelope,
    Integrity,
    State(WorkforceError),
}

impl Workforce {
    /// Detached prototype data. Does not replace a world snapshot or contain
    /// the current terrain/water needed to reopen the settlement.
    pub fn snapshot_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(ROSTER + self.residents.len()*ENTRY + CRC);
        bytes.extend_from_slice(MAGIC);
        bytes.push(self.residents.len() as u8);
        bytes.extend_from_slice(&[0;3]);
        bytes.extend_from_slice(&self.next_id.to_le_bytes());
        bytes.extend_from_slice(&self.camp.checkpoint_bytes());
        for r in &self.residents {
            bytes.extend_from_slice(&r.id.to_le_bytes());
            bytes.push(match r.last_role {Role::Rest=>0,Role::Forage=>1,Role::Timber=>2});
        }
        bytes.extend_from_slice(&crc32(&bytes).to_le_bytes());
        bytes
    }

    pub fn restore_bytes(region: &SurfaceRegion, bytes: &[u8]) -> Result<Self, WorkforceBytesError> {
        use WorkforceBytesError as E;
        if !(ROSTER+CRC..=MAX_WORKFORCE_BYTES).contains(&bytes.len())
            || !bytes.starts_with(MAGIC) || bytes[5..8]!=[0;3]
        {
            return Err(E::Envelope);
        }
        let count=usize::from(bytes[4]);
        if count>CAP || bytes.len()!=ROSTER+count*ENTRY+CRC { return Err(E::Envelope); }
        let end=bytes.len()-CRC;
        let stored=u32::from_le_bytes(bytes[end..].try_into().unwrap());
        if crc32(&bytes[..end])!=stored { return Err(E::Integrity); }

        let mut residents=Vec::with_capacity(count);
        for record in bytes[ROSTER..end].chunks_exact(ENTRY) {
            let id=u64::from_le_bytes(record[..8].try_into().unwrap());
            let last_role=match record[8] {0=>Role::Rest,1=>Role::Forage,2=>Role::Timber,_=>return Err(E::Envelope)};
            residents.push(Resident{id,last_role});
        }
        let next_id=u64::from_le_bytes(bytes[8..HEADER].try_into().unwrap());
        let settlement=bytes[HEADER..ROSTER].try_into().unwrap();
        Workforce::restore(WorkforceCheckpoint{settlement,residents,next_id},region).map_err(E::State)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{settlement::{Settlement, SettlementCheckpointError}, surface_dynamics::Weather,
        terrain_edits::TerrainEdits};

    fn seal(b: &mut [u8]) {
        let end=b.len()-CRC;
        let sum=crc32(&b[..end]);
        b[end..].copy_from_slice(&sum.to_le_bytes());
    }

    #[test]
    fn workforce_bytes_enforce_exact_bounds_integrity_roles_and_roster() {
        use WorkforceBytesError as E;
        let mut region=SurfaceRegion::new(&TerrainEdits::new(1),80,80).unwrap();
        let live=Workforce::attach(Settlement::found(&region,80,80).unwrap(),&region).unwrap();
        let bytes=live.snapshot_bytes();
        assert_eq!(bytes.len(), ROSTER+2*ENTRY+CRC);
        assert_eq!(&bytes[HEADER..ROSTER],live.settlement().checkpoint_bytes().as_slice());
        assert_eq!(Workforce::restore_bytes(&region,&bytes).unwrap(),live);
        for n in 0..bytes.len() {
            assert_eq!(Workforce::restore_bytes(&region,&bytes[..n]),Err(E::Envelope));
        }
        let mut b=bytes.clone(); b.push(0);
        assert_eq!(Workforce::restore_bytes(&region,&b),Err(E::Envelope));
        let mut b=bytes.clone(); b.resize(MAX_WORKFORCE_BYTES+1,0);
        assert_eq!(Workforce::restore_bytes(&region,&b),Err(E::Envelope));
        let mut b=bytes.clone(); b[4]=(CAP+1) as u8; seal(&mut b);
        assert_eq!(Workforce::restore_bytes(&region,&b),Err(E::Envelope));
        let mut b=bytes.clone(); b[5]=1; seal(&mut b);
        assert_eq!(Workforce::restore_bytes(&region,&b),Err(E::Envelope));
        let mut b=bytes.clone(); b[3]=b'2'; seal(&mut b);
        assert_eq!(Workforce::restore_bytes(&region,&b),Err(E::Envelope));
        let mut b=bytes.clone(); b[ROSTER+8]=3;
        assert_eq!(Workforce::restore_bytes(&region,&b),Err(E::Integrity));
        seal(&mut b);
        assert_eq!(Workforce::restore_bytes(&region,&b),Err(E::Envelope));

        for (a,b,next) in [(1u64,1u64,3u64),(5,2,6),(0,2,3),(1,2,2),(1,2,0)] {
            let mut corrupt=bytes.clone();
            corrupt[ROSTER..ROSTER+8].copy_from_slice(&a.to_le_bytes());
            corrupt[ROSTER+ENTRY..ROSTER+ENTRY+8].copy_from_slice(&b.to_le_bytes());
            corrupt[8..HEADER].copy_from_slice(&next.to_le_bytes());
            seal(&mut corrupt);
            assert_eq!(Workforce::restore_bytes(&region,&corrupt),Err(E::State(WorkforceError::InvalidRoster)));
        }
        let mut b=bytes.clone(); b[4]=1; b.drain(ROSTER+ENTRY..ROSTER+2*ENTRY); seal(&mut b);
        assert_eq!(Workforce::restore_bytes(&region,&b),Err(E::State(WorkforceError::InvalidRoster)));

        region.step(Weather::default()).unwrap();
        assert_eq!(Workforce::restore_bytes(&region,&bytes),
            Err(E::State(WorkforceError::Checkpoint(SettlementCheckpointError::WrongLab))));
    }
}
