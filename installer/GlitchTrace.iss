#include "version.iss"
[Setup]
AppId={{385171E8-3D9F-4955-8763-641EC3DD1733}
AppName=GlitchTrace
AppVersion={#ProductVersion}
AppVerName=GlitchTrace {#DisplayVersion}
AppPublisher=NasaatR
AppPublisherURL=https://github.com/NasaatR/Glitch_Trace
AppSupportURL=https://github.com/NasaatR/Glitch_Trace/issues
DefaultDirName={commonpf}\Adobe\Common\Plug-ins\7.0\MediaCore\GlitchTrace
DefaultGroupName=GlitchTrace
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.22000
PrivilegesRequired=admin
OutputDir=..\dist
OutputBaseFilename={#PackagePrefix}_Setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayName=GlitchTrace {#DisplayVersion}
CloseApplications=yes
CloseApplicationsFilter=*.aex
RestartApplications=no
SetupLogging=yes
SetupMutex=Local\Nasaat.GlitchTrace.Setup
LicenseFile=..\LICENSE
InfoBeforeFile=..\docs\INSTALL-NOTICE.txt

[Files]
Source: "..\dist\GlitchTrace.aex"; DestDir: "{app}"; Flags: ignoreversion; BeforeInstall: BackupPrevious
Source: "..\dist\glitchtrace-diagnostics.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\docs\*"; DestDir: "{app}\docs"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "..\PROJECT_STATE.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\THIRD_PARTY_NOTICES.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\third-party-licenses\*"; DestDir: "{app}\third-party-licenses"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\Collect Diagnostics"; Filename: "{app}\glitchtrace-diagnostics.exe"
Name: "{group}\GlitchTrace Help"; Filename: "https://github.com/NasaatR/Glitch_Trace#readme"
Name: "{group}\Uninstall GlitchTrace"; Filename: "{uninstallexe}"

[Code]
var BackupCounter: Integer;
    LegacyRepaired: Boolean;

function RecoveryFilename: String;
var Folder, Candidate: String;
begin
  Folder := ExpandConstant('{commonappdata}\Nasaat\GlitchTrace\Recovery\Inno');
  if not ForceDirectories(Folder) then
    RaiseException('Could not create the recovery directory outside Adobe.');
  repeat
    BackupCounter := BackupCounter + 1;
    Candidate := Folder + '\GlitchTrace-' + GetDateTimeString('yyyymmdd-hhnnss', '-', ':') + '-' + IntToStr(BackupCounter) + '.aex.bak';
  until not FileExists(Candidate);
  Result := Candidate;
end;

procedure RetireLegacyBackupCopies(Folder: String);
var FindRec: TFindRec;
    Source, Backup, Disabled: String;
begin
  if not DirExists(Folder) then exit;
  if FindFirst(Folder + '\*', FindRec) then begin
    try
      repeat
        if (FindRec.Name <> '.') and (FindRec.Name <> '..') and ((FindRec.Attributes and $400) = 0) then begin
          Source := Folder + '\' + FindRec.Name;
          if (FindRec.Attributes and FILE_ATTRIBUTE_DIRECTORY) <> 0 then
            RetireLegacyBackupCopies(Source)
          else if CompareText(FindRec.Name, 'GlitchTrace.aex') = 0 then begin
            Backup := RecoveryFilename;
            if not FileCopy(Source, Backup, True) then
              RaiseException('Could not preserve an old backup plugin before disabling it.');
            if GetSHA256OfFile(Source) <> GetSHA256OfFile(Backup) then
              RaiseException('Recovery copy verification failed.');
            Disabled := Source + '.disabled-' + IntToStr(BackupCounter) + '.bak';
            if not RenameFile(Source, Disabled) then
              RaiseException('Could not disable an old backup plugin. Close Adobe applications and retry.');
          end;
        end;
      until not FindNext(FindRec);
    finally
      FindClose(FindRec);
    end;
  end;
end;

procedure BackupPrevious;
var Existing, Backup: String;
    FindRec: TFindRec;
begin
  if not LegacyRepaired then begin
    RetireLegacyBackupCopies(ExpandConstant('{app}\Backups'));
    if FindFirst(ExpandConstant('{app}\.GlitchTrace-stage-*'), FindRec) then begin
      try
        repeat
          if ((FindRec.Attributes and FILE_ATTRIBUTE_DIRECTORY) <> 0) and ((FindRec.Attributes and $400) = 0) then
            RetireLegacyBackupCopies(ExpandConstant('{app}\') + FindRec.Name);
        until not FindNext(FindRec);
      finally
        FindClose(FindRec);
      end;
    end;
    LegacyRepaired := True;
  end;
  Existing := ExpandConstant('{app}\GlitchTrace.aex');
  if FileExists(Existing) then begin
    Backup := RecoveryFilename;
    if not FileCopy(Existing, Backup, True) then
      RaiseException('Could not back up the existing plugin. Installation stopped before replacement.');
    if GetSHA256OfFile(Existing) <> GetSHA256OfFile(Backup) then
      RaiseException('Plugin backup verification failed. Installation stopped.');
    Log('Previous plugin preserved outside Adobe as a non-loadable .bak file.');
  end;
end;
