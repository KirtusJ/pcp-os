# B1 notes
control: image.json sha256 = 2e76936c78dccb2c269c898651f839b18dd9319b33a3d02b21f501325a741ab3
step1 boot.py --check rc=0 dur=3.580715437s
step1 output: "desktop: 1920x1080 at 1x UI scale" / "Verified x86-64 UEFI boot of the model-free ISO."
review of receipt_boot.py:
- P7 never entered into res["predicates"]; script exit status ignores it.
- pass-line counter uses "  PASS " (uppercase) but kernel prints lowercase "  pass " (main.rs:118) -> counts 0; run2 reported kernel_pass_lines 0, contradicting README 72 without failing anything.
- P6 "  FAIL " uppercase matches kernel's fail format (main.rs:118, 249) -> P6 is sound for that format; also catches "it is in SAFE" (session.rs:276). Does not catch "SELF-TEST(S) FAILED" (main.rs:1061) separately, but that implies a FAIL line.
- P5: -no-reboot makes a guest reset/triple fault also exit QEMU with status 0, so rc==0 does not distinguish ACPI power-off from reset. No serial line marks power-off.
- serial_sha256 is of decoded-with-replace text, not raw bytes.
- P4 flat test samples every 997th pixel; ok as a weak non-flat test.
step2 receipt_boot.py rc=0 dur=13.198950236s
step2 comparison: all predicates identical; iso sha equal; desktop line equal; screendump 1920x1080 sha 502f29e2... identical in both runs (pixel-identical, 0 pixels differ); qemu_exit 0 both; measurement line equal; '^  pass ' count 72 both (script reports 0 both: counter defect).
serial.log differs at 2 lines: L104 idle 20 vs 21 of 22 timer periods (timing); L118 kernel register head 9d6c5e60... vs 41014b6c... (register contents vary run to run, presumably timing-bearing fields).
result serial_sha256 != raw-file sha256 (script hashes decoded text): mine 84dc47d2 vs raw e1ac2b36; run2 76169e54 vs raw 52ce85e2.
power-off test (poweroff_test.py, -no-reboot removed): rc=0 dur=10.3s, QEMU exit 0, BdsDxe banner once -> Q1 TRUE: guest-initiated ACPI power-off, not reset/kill.
negative control (reset_control.py, system_reset): rc=1 dur=69.0s, QEMU did not exit in 60 s (killed by script), banner twice -> Q1 FALSE as expected; test discriminates.
B1.1 NOT SPAWNED: no Agent/Task tool available to this agent; only remote create_session, which cannot see /tmp. Boundary checks done by B1 itself (not independent).
boundary: guest mode line: display: Bochs, 1920x1080, 2 page(s), 16384 KiB of its memory mapped at 0x80000000
boundary: case-insensitive 'fail' lines: 2, all start with '  pass ': 0  non-pass
boundary: '  FAIL ' lines: 0; 'SAFE' lines: 1 (the pass line about SAFE transitions)
boundary: README control byte count 70,440,960 = image.json bytes 70440960
README also claims USB boot and Tailorbird opening: NOT tested by B1.
