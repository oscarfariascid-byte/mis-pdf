[Setup]
AppName=Mis PDF
AppVersion={#Version}
DefaultDirName={autopf}\Mis PDF
PrivilegesRequired=lowest
OutputDir=..\dist
OutputBaseFilename=Mis-PDF-{#Version}-windows-setup

[Files]
Source: "..\app\*"; DestDir: "{app}"; Flags: recursesubdirs

[Icons]
Name: "{autoprograms}\Mis PDF"; Filename: "{app}\visor_pdf.exe"
Name: "{autodesktop}\Mis PDF"; Filename: "{app}\visor_pdf.exe"

[Run]
Filename: "{app}\visor_pdf.exe"; Description: "Abrir Mis PDF"; Flags: nowait postinstall skipifsilent
