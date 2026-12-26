package com.shamelessabyss.demiurge;

public final class RendererRecoveryGateTest {
    private static void check(boolean value) {
        if (!value) throw new AssertionError();
    }

    public static void main(String[] args) {
        RendererRecoveryGate gate = new RendererRecoveryGate();
        gate.setForeground(true);
        long old = gate.session();
        long surface = gate.changeSurface(true);
        check(!gate.onAttached(old, surface, 9));
        check(gate.onConnected(old));
        check(!gate.onConnected(old));
        check(gate.onAttached(old, surface, 9));
        check(!gate.onPresent(old, surface, 9, true));
        check(!gate.onPresent(old, surface, 10, false));
        check(gate.onPresent(old, surface, 10, true));
        check(gate.mayInteract());
        gate.setForeground(false);
        check(!gate.mayInteract());
        check(!gate.onPresent(old, surface, 11, true));
        gate.setForeground(true);
        check(!gate.onPresent(old, surface, 11, true));
        check(gate.armProof(old, surface, 11));
        check(!gate.onPresent(old, surface, 11, true));
        check(gate.onPresent(old, surface, 12, true));

        long detached = gate.changeSurface(false);
        check(!gate.mayInteract());
        check(!gate.onAttached(old, detached, 12));
        long next = gate.changeSurface(true);
        check(!gate.onPresent(old, surface, 13, true));
        check(!gate.requestReplacement(old, surface));
        check(gate.requestReplacement(old, next));
        check(!gate.requestReplacement(old, next));
        check(!gate.onConnected(old));
        check(!gate.onDeath(old + 1));
        check(!gate.mayInteract());
        check(gate.onDeath(old));
        check(!gate.onDeath(old));
        long replacement = gate.session();
        check(replacement != old);
        check(!gate.onConnected(old));
        check(!gate.onAttached(old, next, 20));
        check(gate.onConnected(replacement));
        check(gate.onAttached(replacement, next, 0));
        check(!gate.onPresent(old, next, 20, true));
        check(gate.onPresent(replacement, next, 1, true));
        check(gate.mayInteract());
        check(!gate.requestReplacement(replacement, next));
        check(!gate.mayInteract());
        check(gate.phase() == RendererRecoveryGate.Phase.STOPPED);
        check(!gate.onDeath(replacement));
        check(!gate.onConnected(replacement));

        RendererRecoveryGate timeout = new RendererRecoveryGate();
        timeout.setForeground(true);
        long a = timeout.session();
        long b = timeout.changeSurface(true);
        check(timeout.onConnected(a));
        check(timeout.requestReplacement(a, b));
        timeout.stop(a, b, RendererRecoveryGate.Phase.WAITING_FOR_DEATH);
        check(!timeout.onDeath(a));
        check(!timeout.mayInteract());
        System.out.println("Renderer recovery gate tests passed");
    }
}
