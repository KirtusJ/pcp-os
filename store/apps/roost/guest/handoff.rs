
// Emulated PCP-OS research profile only, after kernel measurement. OVMF may
// leave the PCI bus-master command bit set even after its network driver stops.
// The virtual peer sends nothing to the VM until the new process is admitted.
// Take the single fixture function to a known idle state BEFORE with_queues.
// This confers no process rights. The image pin and all driver checks still apply.
#[cfg(feature = "guest-ethernet")]
pub(crate) fn fixture_handoff(bus: &[BusDevice]) -> Result<&'static str, &'static str> {
    let mut found = bus.iter().filter(|d| (d.vendor, d.device, d.class, d.subclass)
        == (0x1af4, 0x1000, 2, 0));
    let d = found.next().ok_or("fixture NIC absent")?;
    if found.next().is_some() { return Err("ambiguous fixture NIC"); }
    let bar = d.bars[0];
    let base = bar & !3;
    if bar & 3 != 1 || !(0x1000..=0xffe0).contains(&base) {
        return Err("fixture NIC BAR");
    }
    let io = base as u16;
    let former = bus_read(d.bus, d.slot, d.function, 4) as u16;
    // Claim no DMA. Mask legacy interrupts and permit only register access here.
    pci_command(d, (former & !4) | 0x401);
    let state = bus_read(d.bus, d.slot, d.function, 4) as u16;
    if state & 0x405 != 0x401 { return Err("firmware NIC still active"); }
    if !reset(io) { return Err("firmware NIC reset incomplete"); }
    for q in [RX, TX] {
        out16(io + 14, q);
        if in32(io + 8) != 0 { return Err("firmware queue still attached"); }
    }
    pci_command(d, former & !4);
    if bus_read(d.bus, d.slot, d.function, 4) & 4 != 0 {
        return Err("firmware DMA still enabled");
    }
    Ok(if former & 4 != 0 { "reset from firmware" } else { "reset from idle" })
}
