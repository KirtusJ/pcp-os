# Boot receipt: PCP OS model-free x86-64 UEFI ISO at 1920x1080, 4 December 2026

**Status: evidence filed; final receipt (`RECEIPT.md`, `receipt.json`) and calibration record follow in the next commit.**

| Item | Value |
|---|---|
| ISO | `pcp-os-x86_64-uefi-model-free.iso`, 70,440,960 bytes, SHA-256 `2e76936c78dccb2c269c898651f839b18dd9319b33a3d02b21f501325a741ab3` |
| Source checkout | `fd42b4f` (pcp-os) |
| QEMU / firmware | QEMU 8.2.2 (Ubuntu), TCG; OVMF_CODE_4M.fd SHA-256 `ad23261d…b083` (unsigned profile) |
| Official check | `python3 examples/release-media/daily-driver/boot.py --check`: exit 0, `desktop: 1920x1080 at 1x UI scale` (`official_check.log`) |
| Receipt run | `receipt_boot_v2.py run3`: P1–P7 all true (`run3/result.json`) |
| Screen | `run3/desktop.png`, 1920x1080 (PPM screendump SHA-256 `502f29e2…6189`, identical in three runs) |
