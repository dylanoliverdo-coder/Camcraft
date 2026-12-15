## #5817 - which shipped machine files state a slide stroke

**What was decided.** Five more shipped machine files state `stroke` on
each linear axis, as the travel that their description already takes from
a public source: `doosan-dnm-3axis.mch` and `doosan-dnm.mch` (DN Solutions
DNM 4500/5700/6700 catalog: X 1020, Y 570, Z 510 mm), `emco-vmc-200.mch`
(EMCO VMC-200 specification handbook: X 420, Y 330, Z 240 mm),
`maxicam-s0609.mch` (MachineTools.com and the MachineTo supplier tables:
work area X 600, Y 900, Z 100 mm) and `mikron-wf3-dcm-linuxcnc.mch` (the
public LinuxCNC configuration `paulsvc/linuxcnc-mill2-config`: X 500,
Y 500, Z 350 mm). With `fehlmann-picomax55.mch` six files state it. Each
stroke equals the travel max of its axis (the `-L..L` form of
`assets/machines/AGENTS.md`), and each description says so in one phrase.
`post_engine::shipped_strokes` pins the stroke == travel rule and the list.

**Why.** The issue asks for a stroke where a public source gives it, and
for a note where none does. A stroke only adds a span check: a program
that spans more than the slide is refused, a program that fits gets a note.
A stroke that is shorter than the real slide refuses too much; it never
lets a wrong program pass. So the value is taken only where the file
already names the source of its travel. No number was looked up or added
from memory.

**Left without a stroke, and why.** The issue stays open for these
(`Refs #5817`): each needs a public source named in the file first.

- No source for the travel is named in the file (no description, or a
  description that names none): `3axis-vmc.mch` (the mirror-form default,
  no travel), `carbide3d-shapeoko-5-pro-2x2.mch`,
  `carbide3d-shapeoko-5-pro-4x2.mch`, `carbide3d-shapeoko-5-pro-4x4.mch`,
  `grbl-3axis.mch`, `grblhal-3axis.mch`, `haas-dm1.mch`, `haas-dt1.mch`,
  `haas-mini-mill.mch`, `haas-vf2.mch`, `haas-vf2ss.mch`,
  `haas-vf2ssyt.mch`, `inventables-x-carve-1000.mch`,
  `inventables-x-carve-pro-4x2.mch`, `inventables-x-carve-pro-4x4.mch`,
  `lathe.mch`, `linuxcnc-3axis.mch`, `makera-carvera-air.mch`,
  `makera-carvera.mch`, `makera-z1-pro.mch`, `makera-z1.mch`,
  `millturn.mch`, `ooznest-workbee-1000x1500.mch`,
  `sainsmart-genmitsu-3030-prover-ultra.mch`, `sienci-altmill-2x4.mch`,
  `sienci-altmill-4x4.mch`, `sienci-altmill-4x8.mch`, `tilthead.mch`,
  `tinyg-3axis.mch`, `vmc.mch`, and the Tormach files
  `tormach-1100m-plus.mch`, `tormach-1100m.mch`, `tormach-1100mx.mch`,
  `tormach-1300pl.mch`, `tormach-1500mx.mch`, `tormach-15l-slant-pro.mch`,
  `tormach-15lx-slant-pro.mch`, `tormach-24r.mch`,
  `tormach-770m-plus.mch`, `tormach-770m.mch`, `tormach-770mx-ml.mch`,
  `tormach-770mx.mch`, `tormach-8l.mch`, `tormach-pcnc1100-s1.mch`,
  `tormach-pcnc1100-s2.mch`, `tormach-pcnc1100-s3.mch`,
  `tormach-pcnc440.mch`, `tormach-pcnc770-s3.mch`, `tormach-pcnc770.mch`,
  `tormach-xstech-pro.mch`, `tormach-xstech.mch` (their
  `tooling.mount_source` names the page of the spindle mount, not of the
  travel).
- `tormach-770mx-microarc4.mch` and `tormach-770mx-microarc4-right.mch`:
  their sources are for the A axis only.
- `haas-vf2-hrt210.mch`: its X, Y and Z are "the Haas VF-2 file's", which
  names no source; the layout drawing it cites is for the nose height.
- Invented or typical values, not a maker's sheet: `ac-trunnion-mach4.mch`
  (EXAMPLE), `fluidnc-3040.mch`, `haas-vf7-classic.mch`, `grblhal-4axis.mch`
  (EXAMPLE, no linear travel).
- Templates with no linear travel: `g-edm.mch`, `grbl-laser.mch`,
  `sinker-edm.mch`.
- Wire EDM files whose travel is centred on zero (`-L/2..L/2`), not the
  `-L..L` form: `sodick-alc400g.mch`, `sodick-aq600l.mch` (its description
  also says to check the travels), and `agiecut-classic-2s.mch` (X and Y
  are not stated as axes; U and V name no source). A stroke there would be
  the full length, which differs from the travel max that the pinning test
  holds; and the wire EDM check does not judge a span today. Later
  decided in `5817-wire-edm-strokes.md`: these three files now state it.

**Dropped.** Stating a stroke from the travel numbers of the files without
a named source: the numbers may be typical values, and a stroke claims a
physical length. Stating `stroke` = the full length on the centred EDM
files: it needs a decision on the travel form of those files first.

**Cost to change later.** One key per axis and one phrase in the
description per file, plus one line in `STATED` of the pinning test.
