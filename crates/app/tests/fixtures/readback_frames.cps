// Test-only post for CamCraft's frame records. It emits comments and no machine commands.
description = "Read-back frame fixture";
extension = "nc";
capabilities = 1;
programUnits = "mm";
axisInversion = true;
trunnionDatum = true;

function onParameter(name) {
  if (name === "WcsYaw" || name === "WcsFlip" || name === "TrunnionWorkDatum") {
    writeln("(" + name + ")");
  }
}
