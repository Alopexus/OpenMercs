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
        Expect(!download&&!Alone(Here),"I0 a whole package is used, and no feed");
        foreach(var f in all)take(f);
        Expect(Alone(Here),"I0 a setup alone downloads");
        foreach(var f in all.Where(f=>f!=packs[1]))bring(f);
        Expect(!Alone(Here),"I0 part of a package is not a setup alone");
        page=Page.Missing;Render();
        Expect(next.Text=="DOWNLOAD AND INSTALL"&&another.Visible&&another.Text=="CHECK AGAIN"&&Said().Contains("same folder as this setup")
            &&Said().Contains(ReleasePage),"I0 part of a package offers both ways");
        Expect(page==Page.Missing&&Said().Contains(Path.GetFileName(packs[1]))&&!Said().Contains(Path.GetFileName(packs[0])),"I0 the one pack missing is named");
        Shot("I0-one");
        bring(packs[1]);
        var good=File.ReadAllBytes(packs[1]);
        File.WriteAllBytes(packs[1],good.Take(good.Length-1).ToArray());
        another.PerformClick();
        Expect(page==Page.Missing&&Said().Contains("NOT COMPLETE"),"I0 a pack cut off is named");
        Shot("I0-cut");
        var bad=(byte[])good.Clone();bad[bad.Length/2]^=1;
        File.WriteAllBytes(packs[1],bad);
        another.PerformClick();
        Expect(page==Page.Welcome&&!download&&!another.Visible&&another.Text=="CHOOSE ANOTHER FOLDER","I0 goes on once all are there");
        string before=root;root=install;
        page=retry=Page.Shortcuts;
        // The verifier is the setup's own: none has to be beside it.
        File.Move(Path.Combine(Here,Bootstrap),Path.Combine(away,Bootstrap));
        await Execute();
        File.Move(Path.Combine(away,Bootstrap),Path.Combine(Here,Bootstrap));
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
        Expect(page==Page.Done&&Matches(installed,Application.ExecutablePath)&&Matches(helper,Path.Combine(Carried(),Bootstrap))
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
    static void Feed(string fault){
        using(var web=new System.Net.WebClient{Proxy=null})web.DownloadString(System.Environment.GetEnvironmentVariable("OPENMERCS_FIXTURE")+"/fault/"+fault);
    }
    static async Task Until(Func<bool> met,string what,int seconds=30){
        var end=DateTime.UtcNow.AddSeconds(seconds);
        while(!met()){
            if(DateTime.UtcNow>end)throw new Exception("FAILED waiting for "+what);
            await Task.Delay(15);
        }
    }
    async Task Refused(string fault,string says,string shot){
        latest=null;Feed(fault);
        page=Page.Folder;Render();
        await Until(()=>page==Page.Failed,fault);
        Expect(Said().Contains(says)&&next.Text=="TRY AGAIN"&&!Directory.Exists(root),"D3 "+shot+" ("+Said()+")");
        Shot("D3-"+shot);
    }
    // The setup alone in its folder. The feed stands in for GitHub.
    async Task Download(){
        string install=Path.Combine(Here,"Métal 世界 OpenMercs"),kept=Kept(install);
        Expect(download&&page==Page.Welcome&&Said().Contains("downloads the latest release")&&!another.Visible,"D1 a setup alone goes to the feed");
        Shot("D1-welcome");
        agree.Checked=true;root=install;
        page=Page.Folder;Render();
        Expect(!next.Enabled&&detail.Text.Contains("Asking GitHub"),"D2 asks before anything is chosen");
        Shot("D2-asking");
        await Until(()=>latest!=null&&next.Enabled,"the release");
        Expect(detail.Text.Contains(latest.Version)&&detail.Text.Contains("to download")&&detail.Text.Contains("free on this drive"),"D2 version, download and room ("+detail.Text+")");
        Shot("D2-ready");
        ShowDownload(0,1000000000);
        Expect(next.Enabled,"D2 a small release fits");
        ShowDownload(0,latest.Size);
        Expect(!next.Enabled&&status.Text.Contains("Not enough room"),"D2 no room is refused before the download");
        Shot("D2-full");
        await Refused("403","Wait an hour","limited");
        await Refused("503","a fault at the moment","fault");
        await Refused(".sig","does not carry OpenMercs' own signature","signature");
        await Refused("short","did not arrive whole","manifest-cut");
        string feed=System.Environment.GetEnvironmentVariable("OPENMERCS_FIXTURE");
        Feed("slow");
        System.Environment.SetEnvironmentVariable("OPENMERCS_FIXTURE","http://127.0.0.1:9");
        latest=null;page=Page.Folder;Render();
        await Until(()=>page==Page.Failed,"no network");
        Expect(Said().Contains("on the internet"),"D3 no network ("+Said()+")");
        Shot("D3-offline");
        System.Environment.SetEnvironmentVariable("OPENMERCS_FIXTURE",feed);
        next.PerformClick();
        Expect(page==Page.Folder,"D3 try again asks again");
        await Until(()=>latest!=null&&next.Enabled,"the release");
        next.PerformClick();
        Expect(page==Page.Shortcuts&&next.Text=="INSTALL","D4 shortcuts");

        retry=page;
        var work=Execute();
        await Until(()=>part>.2&&pace.Text.Contains("/s"),"a third of it");
        Expect(doing.Text.Contains("Downloading OpenMercs")&&detail.Text.Contains("%")&&pace.Text.Contains("left")&&back.Visible,"D4 progress ("+detail.Text+" / "+pace.Text+")");
        Shot("D4-downloading");
        ProcessDialogKey(Keys.Escape);
        Expect(page==Page.Stopping&&ActiveControl==next&&next.Text=="GO ON"&&Said().Contains(kept),"D5 CANCEL asks first");
        Shot("D5-asks");
        ProcessDialogKey(Keys.Escape);
        Expect(page==Page.Progress&&busy,"D5 Escape goes on");
        Feed("stall");
        await Until(()=>pace.Text.Contains("waiting for the connection"),"a stall to be named",25);
        Shot("D4-waiting");
        Feed("slow");
        back.PerformClick();
        back.PerformClick();
        await work;
        Expect(page==Page.Stopped&&Arrived(root)>0&&Said().Contains(kept)&&!Directory.Exists(install)&&Registry.CurrentUser.ValueCount==0,"D6 kept, nothing installed ("+Said()+")");
        Shot("D6-kept");
        long had=Arrived(root);
        using(var again=new Setup(false,false)){
            Expect(again.download&&again.root==install&&again.Said().Contains("already here"),"D6 a second start finds the folder and the download");
            again.CreateControl();again.latest=latest;again.page=Page.Folder;again.Render();
            Expect(again.detail.Text.Contains("already here"),"D6 its folder page counts it ("+again.detail.Text+")");
            // The helper of a setup that is gone: its pipe closes, it keeps and ends.
            string helper=again.HelperOf(root);
            Expect(helper=="11","D6 a setup that ends leaves a download that is kept ("+helper+")");
        }
        Expect(Arrived(root)>=had,"D6 nothing of it was lost");

        // Its helper ended from outside. What came is kept, and used.
        page=retry=Page.Shortcuts;work=Execute();
        await Until(()=>fetching!=null&&part>.3,"more of it");
        fetching.Kill();await work;
        had=Arrived(root);
        Expect(page==Page.Failed&&had>0&&another.Visible&&another.Text==Delete&&Said().Contains("What has arrived is kept"),"D7 a killed helper ("+Said()+")");
        Shot("D7-ended");
        another.PerformClick();
        await Until(()=>!busy,"deleting");
        Expect(page==Page.Stopped&&!Directory.Exists(kept)&&!File.Exists(Begun)&&Said().Contains("deleted"),"D6 deleted, and nothing left");
        Shot("D6-deleted");
        Feed(".pack");
        next.PerformClick();
        await Until(()=>!busy,"a changed pack");
        Expect(page==Page.Failed&&Said().Contains("not the one the release was signed with")&&!Directory.Exists(install)&&Registry.CurrentUser.ValueCount==0,"D7 a changed pack ("+Said()+")");
        Shot("D7-changed");
        Feed("slow");
        page=retry=Page.Shortcuts;work=Execute();
        await Until(()=>page==Page.Progress&&part>.2,"some of it");
        back.PerformClick();another.PerformClick();await work;
        Expect(page==Page.Stopped&&!Directory.Exists(kept)&&!Directory.Exists(install),"D5 DELETE IT leaves nothing");
        busy=stoppable=true;page=Page.Progress;Render();Show("unpack",latest.Version,1240000000,3100000000,"1.24 GB of 3.10 GB");
        Expect(!back.Visible&&doing.Text.Contains("Checking and unpacking"),"D4 no CANCEL while it installs");
        Shot("D4-unpacking");busy=false;

        Feed("cut");
        page=retry=Page.Shortcuts;Render();next.PerformClick();
        await Until(()=>!busy,"the installation",60);
        Expect(page==Page.Done&&File.Exists(Path.Combine(install,"current.json"))&&!Directory.Exists(kept)&&!File.Exists(Begun),"D8 installed over a connection that broke off three times ("+Said()+")");
        CheckRegistration("D8");
        RunHelper(root,"verify");
        Expect(Vouched(),"D8 the bootstrap is the installed release's");
        using(var again=new Setup(false,false)){
            Expect(again.page==Page.Installed&&again.next.Text=="START OPENMERCS"&&again.Said().Contains("UPDATES page"),"D9 an installation is pointed to, not touched");
            again.Opacity=0;again.ShowInTaskbar=false;again.StartPosition=FormStartPosition.Manual;again.Location=new Point(-10000,-10000);
            again.Show();again.Shot("D9-installed");
        }
        string helperFile=Path.Combine(root,Bootstrap);
        var bootstrap=File.ReadAllBytes(helperFile);
        File.AppendAllText(helperFile,"A");
        Expect(!Vouched(),"D9 a changed bootstrap is not the installed release's");
        page=retry=Page.Shortcuts;await Execute();
        Expect(page==Page.Failed&&Said().Contains("matching the installed bootstrap"),"D9 and the setup does not run it");
        File.WriteAllBytes(helperFile,bootstrap);

        string edited=Path.Combine(Directory.GetDirectories(root).Single(),"mercs-bot.exe");
        File.WriteAllText(edited,"edited");
        repair=true;page=Page.Repair;Render();
        Expect(next.Text=="DOWNLOAD"&&another.Text=="CHOOSE PACKAGE","D10 a repair needs no package");
        Shot("D10-repair");
        next.PerformClick();
        await Until(()=>!busy,"the repair",60);
        Expect(page==Page.Repaired&&!Directory.Exists(kept),"D10 repaired from the feed ("+Said()+")");
        Shot("D10-repaired");
        RunHelper(root,"verify");
        repair=false;
    }
    string HelperOf(string dir){
        using(var p=new System.Diagnostics.Process{StartInfo=Start(Carried(),"fetch "+Quote(dir)+" --progress --attended")}){
            p.StartInfo.RedirectStandardInput=p.StartInfo.RedirectStandardOutput=true;
            p.Start();
            p.StandardOutput.ReadLine();p.StandardOutput.ReadLine();
            p.StandardInput.Close();
            p.StandardOutput.ReadToEnd();p.StandardError.ReadToEnd();p.WaitForExit();
            return p.ExitCode.ToString();
        }
    }
    internal static int RunTest(bool alone){
        Application.EnableVisualStyles();Application.SetCompatibleTextRenderingDefault(false);
        int result=1;
        using(var window=new Setup(false,false)){
            window.ShowInTaskbar=false;window.Opacity=0;
            window.StartPosition=FormStartPosition.Manual;window.Location=new Point(-10000,-10000);
            window.Shown+=async (s,e)=>{
                try{
                    await Task.Yield();
                    if(alone){await window.Download();window.Close();}
                    else{
                        await window.Exercise();
                        window.next.PerformClick();
                    }
                    Expect(window.IsDisposed&&!Directory.GetDirectories(Path.GetTempPath(),"OpenMercs-Setup-*").Any(),"I6 finish without starting, and its own verifier put away");
                    Console.WriteLine(passed+" checks passed");result=0;
                }catch(Exception failure){Console.WriteLine(failure);window.busy=false;window.Close();}
            };
            Application.Run(window);
        }
        return result;
    }
}
internal class Fixture {
    [STAThread] static int Main(string[] args){return Setup.RunTest(args.Length==1&&args[0]=="--download");}
}
