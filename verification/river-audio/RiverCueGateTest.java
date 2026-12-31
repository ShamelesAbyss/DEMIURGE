package com.shamelessabyss.demiurge;
public final class RiverCueGateTest {
    public static void main(String[] args) {
        RiverCueGate g=new RiverCueGate();
        g.setAudible(true);
        assert !g.consider(1,0);
        g.setEnabled(true);
        assert !g.consider(1,0) && !g.consider(0,0);
        assert g.consider(2,0);
        assert !g.consider(2,500) && !g.consider(3,499);
        assert !g.consider(3,500) && g.consider(4,500);
        g.setAudible(false);
        assert !g.consider(5,1000);
        g.setAudible(true);
        assert !g.consider(5,1000) && !g.consider(4,1000);
        g.backoff(1000);
        assert !g.consider(6,2999) && g.consider(7,3000);
        assert g.consider(-1,3500) && !g.consider(-1,4000);
        assert !g.consider(Long.MAX_VALUE,4000);
        g.setEnabled(false);
        assert !g.enabled;
        System.out.println("RiverCueGateTest PASS");
    }
}
