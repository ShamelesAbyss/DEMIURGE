package com.shamelessabyss.demiurge;

public final class WorldControlRefreshTest {
    private static void require(boolean value) {
        if (!value) throw new AssertionError("world control presentation refresh");
    }

    public static void main(String[] args) {
        WorldControlRefresh flow = new WorldControlRefresh();
        StringBuilder events = new StringBuilder();
        Runnable draw = () -> events.append('D');
        Runnable busyToastOnly = () -> events.append('T');
        flow.beforeFiles(true, () -> { events.append('A'); flow.request(true, false, draw); }, busyToastOnly);
        require(events.toString().equals("ADT"));
        events.setLength(0);
        flow.beforeFiles(true, () -> { events.append('A'); flow.request(true, true, draw); }, busyToastOnly);
        flow.request(true, true, draw);
        require(events.toString().equals("AT"));
        if (flow.consumeQueued()) draw.run();
        require(events.toString().equals("ATD") && !flow.consumeQueued());
        flow.beforeFiles(false, () -> { throw new AssertionError("gratuitous refresh"); }, busyToastOnly);
        flow.request(true, true, draw);
        flow.clear();
        require(!flow.consumeQueued());
        System.out.println("PASS Toast-only Files refresh and one isolated pending redraw");
    }
}
