import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.Arrays;

/** Host-only ownership contract; no Android or production renderer changes. */
public final class OriginOwnerContract {
    private static final class Request {
        final long session, ticket, epoch, generation, origin, sequence, baseline;
        Request(long session, long ticket, long epoch, long generation, long origin,
                long sequence, long baseline) {
            this.session=session; this.ticket=ticket; this.epoch=epoch; this.generation=generation;
            this.origin=origin; this.sequence=sequence; this.baseline=baseline;
        }
        boolean same(Request other) {
            return other!=null && session==other.session && ticket==other.ticket && epoch==other.epoch
                && generation==other.generation && origin==other.origin && sequence==other.sequence
                && baseline==other.baseline;
        }
    }

    private static final class Owner {
        final long session, ticket, epoch, generation;
        long origin=1, lastSequence, lastPresent;
        Request pending;
        byte[] issuedPacket;
        boolean consumed;
        Owner(long session,long ticket,long epoch,long generation,long baseline) {
            this.session=session; this.ticket=ticket; this.epoch=epoch; this.generation=generation;
            lastPresent=baseline;
        }
        Request issue(long sequence, byte[] packet) {
            if (pending!=null || sequence<=lastSequence || packet==null || packet.length<48) return null;
            lastSequence=sequence;
            pending=new Request(session,ticket,epoch,generation,origin,sequence,lastPresent);
            issuedPacket=packet.clone();
            consumed=false;
            return pending;
        }
        boolean retire(Request who) {
            // In a live binding the caller must first know this exact request
            // is retired; the unit fixture supplies that state explicitly.
            if (pending==null || !pending.same(who)) return false;
            pending=null; issuedPacket=null; consumed=false; return true;
        }
        boolean advanceAuthority() {
            if (pending!=null || origin==Long.MAX_VALUE) return false;
            ++origin;
            return true;
        }
        boolean admitsDelivery(Request who,byte[] packet) {
            return pending!=null && pending.same(who) && Arrays.equals(issuedPacket,packet);
        }
        boolean onConsumed(Request who) {
            if (pending==null || !pending.same(who) || consumed) return false;
            consumed=true; return true;
        }
        boolean onPresent(Request who,long count) {
            if (!consumed || pending==null || !pending.same(who)
                    || count<=pending.baseline || count<=lastPresent) return false;
            lastPresent=count;
            pending=null;
            issuedPacket=null;
            consumed=false;
            return true;
        }
    }

    private static void check(boolean pass) {
        if (!pass) throw new AssertionError("origin proof accepted incorrectly");
    }
    private static byte[] load(Path dir,String file) throws Exception {
        byte[] bytes=Files.readAllBytes(dir.resolve(file));
        check(bytes.length>=48 && bytes[0]=='D' && bytes[1]=='M' && bytes[2]=='R' && bytes[3]=='1');
        return bytes;
    }
    public static void main(String[] args) throws Exception {
        Path dir=Paths.get(args[0]);
        byte[] prior=load(dir,"ordinary.dmr"), same=load(dir,"same-packet.dmr"),
            changed=load(dir,"changed-world.dmr");
        check(Arrays.equals(prior,same));
        check(!Arrays.equals(same,changed));
        check(Arrays.equals(Arrays.copyOfRange(prior,40,48),Arrays.copyOfRange(changed,40,48)));

        Owner owner=new Owner(7,11,3,13,100);
        Request old=owner.issue(1,prior);
        check(old!=null && owner.admitsDelivery(old,prior) && owner.onConsumed(old));
        check(!owner.advanceAuthority());
        check(owner.retire(old) && owner.advanceAuthority());
        Request next=owner.issue(2,same);
        check(next!=null && next.origin==old.origin+1);
        check(owner.admitsDelivery(next,same));
        check(!owner.admitsDelivery(old,prior) && !owner.admitsDelivery(next,changed));
        check(!owner.onConsumed(old) && !owner.onPresent(old,1000));
        check(owner.onConsumed(next));
        check(!owner.onConsumed(next));
        check(!owner.onPresent(old,1000) && !owner.onPresent(next,100));
        check(!owner.onPresent(new Request(7,12,3,13,next.origin,next.sequence,next.baseline),101));
        check(!owner.onPresent(new Request(8,11,3,13,next.origin,next.sequence,next.baseline),101));
        check(!owner.onPresent(new Request(7,11,4,13,next.origin,next.sequence,next.baseline),101));
        check(!owner.onPresent(new Request(7,11,3,14,next.origin,next.sequence,next.baseline),101));
        check(owner.onPresent(next,101));
        check(!owner.onPresent(next,102));
        check(owner.advanceAuthority());
        Request third=owner.issue(3,changed);
        check(third!=null && owner.admitsDelivery(third,changed) && owner.onConsumed(third));
        check(!owner.onPresent(next,200) && owner.onPresent(third,102));
        check(!owner.retire(third) && owner.issue(3,changed)==null);
        System.out.println("Actual DMR1 same/different world packets at equal revision; owner tuple rejects stale proof");
    }
}
