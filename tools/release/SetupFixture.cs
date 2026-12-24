// Only compiled into the throwaway test executable by test-setup.ps1.
// Nested types shadow the OS services at compile time, including preflight.
using System;
using System.IO;
using System.Drawing;
using System.Linq;
using System.Threading.Tasks;
using System.Windows.Forms;
using System.Collections.Generic;

internal sealed partial class Setup {
    static class Environment {
        public enum SpecialFolder { LocalApplicationData, DesktopDirectory, Programs }
        public static string GetFolderPath(SpecialFolder folder){
            if(folder==SpecialFolder.LocalApplicationData)Directory.CreateDirectory(Path.Combine(Here,"mock","LocalApplicationData","Programs"));
            return Directory.CreateDirectory(Path.Combine(Here,"mock",folder.ToString())).FullName;
        }
    }
    static class Registry {
        public static readonly RegistryKey CurrentUser=new RegistryKey();
    }
    sealed class RegistryKey : IDisposable {
        readonly Dictionary<string,string> values=new Dictionary<string,string>();
        public int ValueCount{get{return values.Count;}}
        public int SubKeyCount{get{return 0;}}
        public RegistryKey OpenSubKey(string key){return ValueCount==0?null:this;}
        public RegistryKey CreateSubKey(string key){return this;}
        public void DeleteSubKey(string key,bool required){values.Clear();}
        public object GetValue(string name){return values.ContainsKey(name)?values[name]:null;}
        public void SetValue(string name,string value){values[name]=value;}
        public void Dispose(){}
    }
    static class Type {
        public static string GetTypeFromProgID(string name,bool required){return name;}
    }
    static class Activator {
        public static object CreateInstance(string name){return new FakeShortcut();}
    }
    sealed class FakeShortcut {
        public string TargetPath{get;set;}
        public string Arguments{get;set;}
        public string WorkingDirectory{get;set;}
        string file;
        public FakeShortcut CreateShortcut(string path){
            file=path;
            if(File.Exists(path)){
                var fields=File.ReadAllLines(path);
                TargetPath=fields[0];Arguments=fields[1];WorkingDirectory=fields[2];
            }
            return this;
        }
        public void Save(){File.WriteAllLines(file,new[]{TargetPath,Arguments,WorkingDirectory});}
    }
    [System.Runtime.InteropServices.DllImport("user32.dll")]
    static extern IntPtr SendMessage(IntPtr handle,int message,IntPtr key,IntPtr flags);
    static void Space(Control control){
        SendMessage(control.Handle,0x100,(IntPtr)Keys.Space,IntPtr.Zero);
        SendMessage(control.Handle,0x101,(IntPtr)Keys.Space,IntPtr.Zero);
    }
    static int passed;
    static void Expect(bool condition,string what){
        if(!condition)throw new Exception("FAILED "+what);
        Console.WriteLine("PASS "+what);passed++;
    }
    void Shot(string name){
        Refresh();
        using(var shot=new Bitmap(Width,Height)){
            DrawToBitmap(shot,BoundsAtOrigin());
            using(var bounds=shot.Clone(new Rectangle(PointToClient(Location).X*-1,PointToClient(Location).Y*-1,760,520),shot.PixelFormat))
                bounds.Save(Path.Combine(Here,name+".png"),System.Drawing.Imaging.ImageFormat.Png);
        }
    }
    void CheckRegistration(string stage) {
        var mock=Registry.CurrentUser;
        string setup="\""+Path.Combine(root,"OpenMercs-Setup.exe")+"\"";
        Expect(Key==@"Software\Microsoft\Windows\CurrentVersion\Uninstall\"+Registration
            && root.Contains(" ") && mock.ValueCount==4
            && (string)mock.GetValue("DisplayName")==Product
            && (string)mock.GetValue("InstallLocation")==root
            && (string)mock.GetValue("UninstallString")==setup+" --remove"
            && (string)mock.GetValue("ModifyPath")==setup+" --repair",stage+" exact mock registration");
    }
    // The setup got alone, with some of the package, and with a damaged one.
    async Task MissingFiles(string install){
        var packs=Directory.GetFiles(Here,"windows-x64-*.pack").OrderBy(f=>f).ToArray();
        var all=packs.Concat(new[]{"windows-x64.json","windows-x64.sig"}.Select(f=>Path.Combine(Here,f))).ToArray();
        string away=Directory.CreateDirectory(Path.Combine(Here,"away")).FullName;
        Action<string> take=f=>File.Move(f,Path.Combine(away,Path.GetFileName(f)));
        Action<string> bring=f=>File.Move(Path.Combine(away,Path.GetFileName(f)),f);
        Expect(packs.Length>1&&Missing(Here)==null,"a whole package misses nothing");
        foreach(var f in all)take(f);
        page=Page.Missing;Render();
        Expect(Said().Contains("windows-x64.json")&&Said().Contains("same folder as this setup")&&Said().Contains(ReleasePage)
            &&another.Visible&&next.Text=="CHECK AGAIN","I0 a setup alone says what belongs beside it");
        Shot("I0-alone");
        foreach(var f in all.Where(f=>f!=packs[1]))bring(f);
        ProcessDialogKey(Keys.Enter);
        Expect(page==Page.Missing&&Said().Contains(Path.GetFileName(packs[1]))&&!Said().Contains(Path.GetFileName(packs[0])),"I0 the one pack missing is named");
        Shot("I0-one");
        bring(packs[1]);
        var good=File.ReadAllBytes(packs[1]);
        File.WriteAllBytes(packs[1],good.Take(good.Length-1).ToArray());
        ProcessDialogKey(Keys.Enter);
        Expect(page==Page.Missing&&Said().Contains("NOT COMPLETE"),"I0 a pack cut off is named");
        Shot("I0-cut");
        var bad=(byte[])good.Clone();bad[bad.Length/2]^=1;
        File.WriteAllBytes(packs[1],bad);
        ProcessDialogKey(Keys.Enter);
        Expect(page==Page.Welcome&&!another.Visible&&another.Text=="CHOOSE ANOTHER FOLDER","I0 goes on once all are there");
        string before=root;root=install;
        page=retry=Page.Shortcuts;
        await Execute();
        Expect(page==Page.Failed&&Said().Contains("DAMAGED")&&Said().Contains(Path.GetFileName(packs[1]))&&!File.Exists(Path.Combine(install,"current.json"))
            &&Registry.CurrentUser.ValueCount==0,"I7 the damaged pack is named and nothing registered ("+Said()+")");
        Shot("I7-damaged");
        File.WriteAllBytes(packs[1],good);
        root=before;existing=false;page=Page.Welcome;Render();
    }
    async Task Exercise(){
        await MissingFiles(Path.Combine(Here,"Damaged"));
        string install=Path.Combine(Here,"Métal 世界 "+new string('W',61)+" OpenMercs");
        string desk=Link(Environment.SpecialFolder.DesktopDirectory),start=Link(Environment.SpecialFolder.Programs);
        Expect(ClientSize==new Size(760,520)&&ActiveControl==next,"I1 size and focus");
        Shot("I1");
        ProcessDialogKey(Keys.Enter);
        Expect(ActiveControl==agree&&!next.Enabled,"I2 notice blocks continue");
        var notice=body.Controls.OfType<Panel>().SelectMany(p=>p.Controls.OfType<Panel>()).SelectMany(p=>p.Controls.OfType<TextBox>()).Single(t=>t.ReadOnly);
        Expect(notice.Text.Contains("version 3 only (GPLv3)")&&notice.Text.Contains("licences/COPYING")&&
               notice.Text.Contains("https://alopex.com.au")&&!notice.Text.Contains("pending"),"I2 engine terms and credits");
#if DISTRIBUTION
        Expect(Product=="OpenMercs"&&Registration=="OpenMercs"&&!agree.Text.Contains("private")&&
               !Text.Contains("Review")&&Path.GetFileName(desk)=="OpenMercs.lnk","I2 distribution identity");
#else
        Expect(Product=="OpenMercs Review"&&Registration=="OpenMercsReview"&&agree.Text.Contains("private"),"I2 review identity");
#endif
        Shot("I2");
        ProcessDialogKey(Keys.Tab);
        Expect(ActiveControl==back,"Tab to Cancel");
        ProcessDialogKey(Keys.Shift|Keys.Tab);
        Expect(ActiveControl==agree,"reverse Tab");
        Space(agree);
        Expect(agree.Checked&&next.Enabled,"Space acknowledges notice");
        ProcessDialogKey(Keys.Enter);
        target.Text=@"D:relative";
        Expect(!next.Enabled&&status.Text.Length>0,"I3 invalid path");
        Shot("I3-error");
        target.Focus();target.Text=install;
        Expect(next.Enabled&&root==install,"I3 Unicode path");
        target.SelectionStart=target.TextLength;target.ScrollToCaret();
        Shot("I3");
        ShowSpace(1024,0);
        Expect(!next.Enabled&&status.Text.Contains("Not enough"),"I3 insufficient space");
        Shot("I3-full");
        CheckFolder();
        ProcessDialogKey(Keys.Enter);
        Expect(desktop.Checked&&menu.Checked&&ActiveControl==next,"I4 shortcuts on");
        Shot("I4");
        retry=page;
        var work=Execute();
        Shot("I5");
        ProcessDialogKey(Keys.Escape);
        await work;
        Expect(page==Page.Failed&&!Directory.Exists(install),"I5 cancel before writing");
        Shot("I7");
        another.PerformClick();
        Expect(page==Page.Folder,"I7 return to folder");
        next.PerformClick();
        package=Path.Combine(Here,"missing");
        await Execute();
        Expect(page==Page.Failed&&!Directory.Exists(install)&&Registry.CurrentUser.ValueCount==0,"I7 incomplete package writes nothing");
        Shot("I7-package");
        package=Here;
        next.PerformClick();
        while(busy)await Task.Delay(20);
        Expect(page==Page.Done,"I7 retry succeeds");

        Shot("I6");
        Expect(launch.Checked&&File.Exists(desk)&&File.Exists(start)&&Registry.CurrentUser.ValueCount==4,"I6 launch default and test registration");
        CheckRegistration("I6");
        string state=Path.Combine(root,"current.json");
        var previous=File.ReadAllBytes(state);
        string slot=Directory.GetDirectories(root).Single();
        string edited=Path.Combine(slot,"mercs-bot.exe"),extra=Path.Combine(slot,"user.txt");
        File.WriteAllText(edited,"edited");File.WriteAllText(extra,"keep");
        repair=true;page=retry=Page.Repair;Render();Shot("I9-choose");
        work=Execute();Shot("I9-repairing");back.PerformClick();await work;
        Expect(page==Page.Failed&&File.ReadAllBytes(state).SequenceEqual(previous)&&File.ReadAllText(edited)=="edited","I9 cancelled repair preserves slot and state");
        await Execute();
        Expect(page==Page.Repaired,"I9 repaired");Shot("I9-repaired");
        CheckRegistration("I9");
        RunHelper(root,"verify");
        repair=false;removing=true;page=retry=Page.Remove;Render();
        Expect(ActiveControl==back,"I8 safe initial focus");Shot("I8");
        work=Execute();Shot("I8-removing");await work;
        Expect(page==Page.Removed&&!File.Exists(state)&&Registry.CurrentUser.ValueCount==0&&!File.Exists(desk)&&!File.Exists(start),"I8 removed");
        Shot("I8-removed");
        Expect(File.ReadAllText(edited)=="edited"&&File.ReadAllText(extra)=="keep","modified and unlisted files retained");
        removing=false;page=Page.Folder;Render();
        Expect(!next.Enabled,"preserved files block unsafe reuse");
        target.Text=Path.Combine(Here,"Clean");
        next.PerformClick();await Execute();
        Expect(page==Page.Done,"fresh install for clean cycle");
        removing=true;await Execute();
        Expect(page==Page.Removed&&!CheckDestination(root),"clean removal destination accepted");
        removing=false;existing=false;await Execute();
        Expect(page==Page.Done,"clean reinstall");
        RunHelper(root,"verify");
        await AnotherBuild();
        launch.Select();Space(launch);
        Expect(!launch.Checked,"Space clears start choice");
    }
    string Said(){
        var text=new List<string>();
        Action<Control> walk=null;
        walk=c=>{foreach(Control x in c.Controls){text.Add(x.Text);walk(x);}};
        walk(body);
        return String.Join(" | ",text.Where(s=>s.Length>0));
    }
    // Another build's setup against this folder. This fixture is setup B; the
    // files of build A are stood in for by bytes that differ from B's: the
    // setup built beside the fixture by test-setup.ps1, and the bootstrap with
    // one byte added. Neither leftover is run again after removal.
    async Task AnotherBuild(){
        string installed=Path.Combine(root,InstalledName),helper=Path.Combine(root,Bootstrap);
        string other=Path.Combine(Here,"Setup.exe"),marker=Path.Combine(root,Marker);
        Expect(Plain(other)&&!Matches(other,Application.ExecutablePath),"another build's setup differs from this one");
        removing=true;await Execute();
        Expect(page==Page.Removed&&Removed(root)&&Registry.CurrentUser.ValueCount==0,"build A removed");
        File.Copy(other,installed,true);
        File.AppendAllText(helper,"A");
        var left=File.ReadAllBytes(helper);
        removing=false;existing=false;
        File.Delete(installed);Directory.CreateDirectory(installed);
        await Execute();
        Expect(page==Page.Failed&&Directory.Exists(installed)&&File.ReadAllBytes(helper).SequenceEqual(left)&&File.Exists(marker)
            &&Registry.CurrentUser.ValueCount==0,"a directory named like the setup still refuses another build ("+Said()+")");
        Directory.Delete(installed);File.Copy(other,installed);
        existing=false;await Execute();
        Expect(page==Page.Done&&Matches(installed,Application.ExecutablePath)&&Matches(helper,Path.Combine(Here,Bootstrap))
            &&File.Exists(Path.Combine(root,"current.json"))&&!File.Exists(marker),"setup B installs over what removal of A left ("+Said()+")");
        Expect(Registry.CurrentUser.ValueCount==4&&(string)Registry.CurrentUser.GetValue("InstallLocation")==root
            &&(string)Registry.CurrentUser.GetValue("UninstallString")=="\""+installed+"\" --remove","B registered");
        RunHelper(root,"verify");
        var state=File.ReadAllBytes(Path.Combine(root,"current.json"));
        File.Copy(other,installed,true);
        await Execute();
        Expect(page==Page.Failed&&File.ReadAllBytes(Path.Combine(root,"current.json")).SequenceEqual(state)&&Matches(installed,other)
            &&Said().IndexOf("update it from the launcher",StringComparison.OrdinalIgnoreCase)>=0,"another build's setup is refused by a live installation ("+Said()+")");
        File.Copy(Application.ExecutablePath,installed,true);
        await Execute();
        Expect(page==Page.Done,"the installation's own setup resumes after the refusal");
    }
    internal static int RunTest(){
        Application.EnableVisualStyles();Application.SetCompatibleTextRenderingDefault(false);
        int result=1;
        using(var window=new Setup(false,false)){
            window.ShowInTaskbar=false;window.Opacity=0;
            window.StartPosition=FormStartPosition.Manual;window.Location=new Point(-10000,-10000);
            window.Shown+=async (s,e)=>{
                try{
                    await Task.Yield();
                    await window.Exercise();
                    window.next.PerformClick();
                    Expect(window.IsDisposed,"I6 finish without starting");
                    Console.WriteLine(passed+" checks passed");result=0;
                }catch(Exception failure){Console.WriteLine(failure);window.busy=false;window.Close();}
            };
            Application.Run(window);
        }
        return result;
    }
}
internal class Fixture {
    [STAThread] static int Main(){return Setup.RunTest();}
}
