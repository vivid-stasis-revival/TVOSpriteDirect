#load "modify_gmls/import.csx"
using System.IO;

EnsureDataLoaded();
var directory = Path.Combine(Path.GetDirectoryName(ScriptPath), "modify_gmls");
DirectSpriteGml.Install(Data, DirectSpriteGml.Source(Data, directory));
ScriptMessage("Installed " + DirectSpriteGml.Entry);
