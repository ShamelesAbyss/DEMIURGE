package com.shamelessabyss.demiurge;
public final class RealmPresentationCadenceTest {
    private static final long MS = 1_000_000L;
    public static void main(String[] args) {
        RealmPresentationCadence p = new RealmPresentationCadence();
        long t=1000*MS;
        assert p.targetHz() == 30 && !p.smoothRequested() && p.idleDue(t);
        p.packetPosted(t, MS);
        assert !p.idleDue(t + 16 * MS) && p.idleDue(t + 33 * MS);
        assert p.idleDelayMs(t) == 32 && p.idleDelayMs(t + 100 * MS) == 0;
        for (int i=0;i<3;i++) p.packetPosted(t+=33*MS,18*MS);
        assert p.targetHz() == 20 && !p.idleDue(t+33*MS) && p.idleDue(t+50*MS);
        for (int i=0;i<59;i++) p.packetPosted(t+=50*MS,MS);
        assert p.targetHz()==20;
        p.packetPosted(t+=50*MS,MS);
        assert p.targetHz()==30;
        p.setSmooth(true);
        assert p.targetHz()==60 && p.smoothRequested() && p.idleDue(t);
        for (int i=0;i<3;i++) p.packetPosted(t+=16*MS,10*MS);
        assert p.targetHz()==30;
        for (int i=0;i<3;i++) p.packetPosted(t+=33*MS,18*MS);
        assert p.targetHz()==20;
        p.clearDeadline();
        assert p.targetHz()==20 && p.idleDue(t);
        for (int i=0;i<60;i++) p.packetPosted(t+=50*MS,MS);
        assert p.targetHz()==30;
        for (int i=0;i<60;i++) p.packetPosted(t+=33*MS,MS);
        assert p.targetHz()==60;
        p.packetPosted(t+=1000*MS,MS);
        assert !p.idleDue(t) && p.idleDue(t+16*MS);
        for (long refresh : new long[]{60,120}) {
            p.setSmooth(false);
            long ticks=0;
            for (long f=0;f<refresh*10;f++) {
                long frame=f*1_000_000_000L/refresh;
                if(p.idleDue(frame)){
                    p.packetPosted(frame, MS);
                    ticks++;
                }
            }
            assert ticks == 300 : ticks;
            p.setSmooth(false);
            ticks = 0;
            for (long f=0;f<refresh*10;f++) {
                long frame=f*1_000_000_000L/refresh;
                if(p.urgentDue(frame)){
                    p.packetPosted(frame, MS);
                    ticks++;
                }
            }
            assert ticks == 600 : ticks;
        }
        System.out.println("RealmPresentationCadenceTest PASS");
    }
}
