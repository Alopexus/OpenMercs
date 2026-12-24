// Desktop setup. The native verifier is the only program that writes the game payload.
using System;
using System.IO;
using System.Linq;
using System.Text;
using System.Drawing;
using System.Diagnostics;
using System.Reflection;
using System.Windows.Forms;
using Microsoft.Win32;
using System.Threading.Tasks;
using System.Runtime.InteropServices;

internal sealed partial class Setup : Form {
    static readonly Color Gold=Color.FromArgb(242,178,51), Bright=Color.FromArgb(255,210,107),
        Bone=Color.FromArgb(237,230,216), Reading=Color.FromArgb(201,192,176), Muted=Color.FromArgb(154,139,116),
        Ink=Color.FromArgb(7,8,10), Raised=Color.FromArgb(12,13,16), Bad=Color.FromArgb(255,75,58);
    static readonly string Here=AppDomain.CurrentDomain.BaseDirectory;
    // Review installs retain their own registration, shortcuts and destination.
#if DISTRIBUTION
    const string Product="OpenMercs", Registration="OpenMercs";
    const string Introduction="The engine uses GPLv3. Game files, music and third-party works have separate terms.";
    const string Acknowledgement="I understand I need my own copy of the game.";
#else
    const string Product="OpenMercs Review", Registration="OpenMercsReview";
    const string Introduction="This local build is for private testing. Keep the package and your game files private.";
    const string Acknowledgement="I understand this is a private test build.";
#endif
    const string Key=@"Software\Microsoft\Windows\CurrentVersion\Uninstall\"+Registration;
    const string InstalledName="OpenMercs-Setup.exe", Bootstrap="mercs-update.exe", Marker=".openmercs-removed";
    enum Page { Welcome, Notice, Folder, Shortcuts, Progress, Done, Failed, Remove, Repair, Removed, Repaired, Missing }
    Page page, retry;
    bool busy, removing, existing, repair, cancelled;
    string package=Here;
    string root=DefaultFolder();
    static string DefaultFolder(){
        string local=Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
        string programs=Path.Combine(local,"Programs");
        return Path.Combine(Directory.Exists(programs)?programs:local,Product);
    }
    readonly Panel body=new Panel(), side=new Panel(), bar=new Panel();
    readonly ActionButton back=new ActionButton(), next=new ActionButton();
    readonly Tick desktop=new Tick{Checked=true}, menu=new Tick{Checked=true}, agree=new Tick(), launch=new Tick{Checked=true};
    readonly TextBox target=new TextBox();
    Label status, detail;
    readonly Timer pulse=new Timer{Interval=40};
    int offset;

    // WinForms uses GDI for native edits and GDI+ for owner-drawn controls.
    // Keep both registrations private to this setup process.
    [DllImport("gdi32.dll")]
    static extern IntPtr AddFontMemResourceEx(IntPtr data,uint length,IntPtr reserved,out uint count);
    static readonly System.Collections.Generic.List<System.Drawing.Text.PrivateFontCollection> fonts=
        new System.Collections.Generic.List<System.Drawing.Text.PrivateFontCollection>();
    static Font Face(string name,int size,bool bold=false) {
        var collection=new System.Drawing.Text.PrivateFontCollection();
        using(var stream=Assembly.GetExecutingAssembly().GetManifestResourceStream(name)){
            var bytes=new BinaryReader(stream).ReadBytes((int)stream.Length);
            var ptr=Marshal.AllocCoTaskMem(bytes.Length);
            try{
                Marshal.Copy(bytes,0,ptr,bytes.Length);
                uint count;
                AddFontMemResourceEx(ptr,(uint)bytes.Length,IntPtr.Zero,out count);
                collection.AddMemoryFont(ptr,bytes.Length);
            }finally{Marshal.FreeCoTaskMem(ptr);}
        }
        fonts.Add(collection);
        return new Font(collection.Families[0],size,bold?FontStyle.Bold:FontStyle.Regular,GraphicsUnit.Pixel);
    }
    static readonly Font Title=Face("bold",30,true), Primary=Face("bold",17,true), Secondary=Face("bold",15,true),
        Current=Face("bold",14,true), Step=Face("semibold",14), Body=Face("regular",16),
        Small=Face("regular",14), Data=Face("mono",13);
    static Image Art(string name) {
        using(var input=Assembly.GetExecutingAssembly().GetManifestResourceStream(name))
        using(var source=Image.FromStream(input)) return new Bitmap(source);
    }
    static void Tracked(Graphics g,string s,Font face,Color color,float tracking,float x,float center,bool centered=false) {
        g.TextRenderingHint=System.Drawing.Text.TextRenderingHint.AntiAliasGridFit;
        var format=StringFormat.GenericTypographic;
        format.FormatFlags|=StringFormatFlags.MeasureTrailingSpaces;
        float width=g.MeasureString(s,face,2000,format).Width+(s.Length-1)*tracking;
        if(centered)x-=width/2;
        float y=center-face.GetHeight(g)/2;
        using(var brush=new SolidBrush(color)){
            foreach(char c in s){
                g.DrawString(c.ToString(),face,brush,x,y,format);
                x+=g.MeasureString(c.ToString(),face,2000,format).Width+tracking;
            }
        }
        format.Dispose();
    }
    static void Box(Graphics g,Rectangle rect,Color fill,Color edge,int radius=4,int stroke=1) {
        g.SmoothingMode=System.Drawing.Drawing2D.SmoothingMode.AntiAlias;
        int d=radius*2;
        using(var path=new System.Drawing.Drawing2D.GraphicsPath())
        using(var pen=new Pen(edge,stroke))
        using(var brush=new SolidBrush(fill)){
            path.AddArc(rect.Left,rect.Top,d,d,180,90);
            path.AddArc(rect.Right-d,rect.Top,d,d,270,90);
            path.AddArc(rect.Right-d,rect.Bottom-d,d,d,0,90);
            path.AddArc(rect.Left,rect.Bottom-d,d,d,90,90);
            path.CloseFigure();
            g.FillPath(brush,path);g.DrawPath(pen,path);
        }
    }
    static void Check(Graphics g,int x,int y,Color color){
        using(var pen=new Pen(color,2)){
            g.SmoothingMode=System.Drawing.Drawing2D.SmoothingMode.AntiAlias;
            g.DrawLines(pen,new[]{new Point(x,y+6),new Point(x+4,y+10),new Point(x+11,y)});
        }
    }
    sealed class ActionButton : Button {
        public bool MainAction, Danger;
        bool hover, down;
        public ActionButton(){
            FlatStyle=FlatStyle.Flat;Cursor=Cursors.Hand;
            MouseEnter+=(s,e)=>{hover=true;Invalidate();};
            MouseLeave+=(s,e)=>{hover=false;Invalidate();};
            MouseDown+=(s,e)=>{down=true;Invalidate();};
            MouseUp+=(s,e)=>{down=false;Invalidate();};
        }
        protected override void OnPaint(PaintEventArgs e){
            var g=e.Graphics;g.Clear(Parent.BackColor);
            Color fill=!Enabled?Color.FromArgb(21,22,25):Danger?Color.FromArgb(hover?65:32,18,18):
                MainAction?(down?Color.FromArgb(176,122,34):hover?Bright:Gold):
                down?Color.FromArgb(56,57,59):hover?Color.FromArgb(42,43,45):Color.FromArgb(27,28,30);
            Color edge=Danger?Color.FromArgb(136,45,37):Enabled&&MainAction?fill:
                hover&&Enabled?Muted:Color.FromArgb(73,74,76);
            if(FindForm().ActiveControl==this)Box(g,new Rectangle(1,1,Width-3,Height-3),Color.Transparent,Bright,8,2);
            Box(g,new Rectangle(5,5,Width-11,Height-11),fill,edge);
            var face=MainAction?Primary:Secondary;
            var text=!Enabled?Color.FromArgb(107,90,72):Danger?Bad:MainAction?Color.FromArgb(26,20,16):Bone;
            Tracked(g,Text,face,text,MainAction?2:1.5f,Width/2,Height/2,true);
        }
    }
    sealed class Tick : CheckBox {
        public Tick(){Cursor=Cursors.Hand;FlatStyle=FlatStyle.Flat;}
        protected override void OnPaint(PaintEventArgs e){
            var g=e.Graphics;g.Clear(Parent.BackColor);
            if(FindForm().ActiveControl==this)Box(g,new Rectangle(1,1,Width-3,Height-3),Color.Transparent,Bright,4,2);
            bool hover=ClientRectangle.Contains(PointToClient(MousePosition));
            Box(g,new Rectangle(5,5,19,19),Checked?(hover?Bright:Gold):Ink,hover?Bright:Checked?Gold:Muted);
            if(Checked)Check(g,9,10,Ink);
            g.TextRenderingHint=System.Drawing.Text.TextRenderingHint.AntiAliasGridFit;
            using(var brush=new SolidBrush(Bone))g.DrawString(Text,Body,brush,32,5);
        }
    }
    static T Put<T>(Control parent,T c,int x,int y,int w,int h,string text) where T:Control {
        c.SetBounds(x,y,w,h);c.Text=text;c.TabIndex=parent.Controls.Count;
        parent.Controls.Add(c);return c;
    }
    sealed class Paragraph : Label {
        public Action<Graphics> Decorate;
        protected override void OnPaint(PaintEventArgs e){
            var g=e.Graphics;
            g.TextRenderingHint=System.Drawing.Text.TextRenderingHint.AntiAliasGridFit;
            using(var brush=new SolidBrush(ForeColor))
            using(var format=StringFormat.GenericTypographic){
                float y=Padding.Top;
                string rest=Text;
                while(rest.Length>0&&y<Height){
                    int count,lines;
                    g.MeasureString(rest,Font,new SizeF(Width-Padding.Horizontal,Font.GetHeight(g)+1),format,out count,out lines);
                    if(count==0)break;
                    g.DrawString(rest.Substring(0,count),Font,brush,Padding.Left,y,format);
                    rest=rest.Substring(count);
                    y+=Font==Body?23:Font==Small?19:17;
                }
                if(Decorate!=null)Decorate(g);
            }
        }
    }
    void Notice(string text,bool warning=false,bool error=false){
        var c=Copy(52,42,text);c.Font=Small;c.ForeColor=Bone;
        c.Padding=new Padding(33,11,0,0);
        c.BackColor=error?Color.FromArgb(28,14,14):warning?Color.FromArgb(16,17,19):Color.FromArgb(17,23,16);
        c.Decorate=(g)=>{
            var edge=error?Color.FromArgb(125,40,32):warning?Color.FromArgb(49,50,52):Color.FromArgb(70,98,48);
            using(var dot=new SolidBrush(error?Bad:warning?Bright:Color.FromArgb(143,209,106))){
                Box(g,new Rectangle(0,0,438,41),Color.Transparent,edge,6);
                g.FillEllipse(dot,15,17,8,8);
            }
        };
    }
    Paragraph Copy(int y,int height,string text){
        return Put(body,new Paragraph{Font=Body,UseCompatibleTextRendering=true,UseMnemonic=false,ForeColor=Reading},5,y,439,height,text);
    }
    void Option(Tick box,int y,int width,string label){Put(body,box,0,y-5,width+10,30,label);}
    void PaintSide(object sender,PaintEventArgs e){
        if(removing||repair)return;
        var g=e.Graphics;
        var steps=new[]{"WELCOME","NOTICE","FOLDER","SHORTCUTS","INSTALLING"};
        int current=page==Page.Failed?4:page==Page.Missing?0:(int)page;
        for(int i=0;i<steps.Length;i++){
            int y=336+32*i;
            if(i==current){
                using(var fill=new SolidBrush(Color.FromArgb(15,255,255,255)))g.FillRectangle(fill,0,y,240,32);
                using(var accent=new SolidBrush(Gold))g.FillRectangle(accent,0,y,2,32);
            }
            if(i<current)Check(g,24,y+10,Color.FromArgb(143,209,106));
            Tracked(g,steps[i],i==current?Current:Step,i==current?Color.White:i<current?Bone:Muted,1.4f,i<current?42:24,y+16);
        }
    }
    Setup(bool uninstall,bool modify) {
        Text=Product+"   /   Setup";
        Icon=Icon.ExtractAssociatedIcon(Application.ExecutablePath);
        AutoScaleMode=AutoScaleMode.None;FormBorderStyle=FormBorderStyle.FixedDialog;
        ClientSize=new Size(760,520);StartPosition=FormStartPosition.CenterScreen;
        MaximizeBox=false;BackColor=Ink;
        side.SetBounds(0,0,240,520);Controls.Add(side);
        using(var scene=Art("scene"))
        using(var logo=Art("wordmark")){
            var image=new Bitmap(240,520);
            using(var g=Graphics.FromImage(image)){
                g.InterpolationMode=System.Drawing.Drawing2D.InterpolationMode.HighQualityBicubic;
                float width=scene.Width*520f/scene.Height;
                g.DrawImage(scene,(240-width)*.71f,0,width,520);
                using(var shade=new System.Drawing.Drawing2D.LinearGradientBrush(new Rectangle(0,0,240,520),Ink,Ink,90f)){
                    shade.InterpolationColors=new System.Drawing.Drawing2D.ColorBlend{
                        Positions=new[]{0f,.3f,.5f,.72f,1f},
                        Colors=new[]{Color.FromArgb(235,Ink),Color.FromArgb(76,Ink),Color.FromArgb(153,Ink),Color.FromArgb(245,Ink),Color.FromArgb(245,Ink)}};
                    g.FillRectangle(shade,0,0,240,520);
                }
                g.DrawImage(logo,16,3,208,208f*logo.Height/logo.Width);
            }
            side.BackgroundImage=image;side.BackgroundImageLayout=ImageLayout.None;
        }
        side.Paint+=PaintSide;
        Put(this,new Panel{BackColor=Color.FromArgb(42,43,44)},240,0,1,520,"");
        Put(this,body,276,34,449,402,"");
        Put(this,bar,241,449,519,71,"");bar.BackColor=Raised;
        Put(this,new Panel{BackColor=Color.FromArgb(32,33,35)},241,448,519,1,"");
        Put(bar,back,27,11,103,50,"CANCEL");
        Put(bar,next,349,9,143,54,"CONTINUE");
        Put(bar,another,128,11,225,50,"CHOOSE ANOTHER FOLDER");
        another.Click+=(s,e)=>{
            if(page==Page.Missing){
                try{Process.Start(ReleasePage);}
                catch(Exception){MessageBox.Show(this,"Open this page in your browser:\n"+ReleasePage,Text);}
                return;
            }
            page=Page.Folder;Render();
        };
        AcceptButton=next;CancelButton=back;
        FormClosing+=(s,e)=>{if(busy)e.Cancel=true;};
        back.Click+=(s,e)=>{
            if(!busy){Close();return;}
            cancelled=true;back.Enabled=false;detail.Text="Cancelling…";
        };
        next.Click+=(s,e)=>Advance();
        agree.CheckedChanged+=(s,e)=>next.Enabled=agree.Checked;
        target.BorderStyle=BorderStyle.None;target.ForeColor=Bone;target.BackColor=Raised;
        target.Font=Data;target.AccessibleName="Install to";
        target.TextChanged+=(s,e)=>CheckFolder();
        target.GotFocus+=RefreshField;target.LostFocus+=RefreshField;
        pulse.Tick+=(s,e)=>{offset=(offset+6)%658;body.Invalidate(new Rectangle(5,91,439,6));};
        body.Paint+=PaintBody;
        removing=uninstall;repair=modify;
        if(removing||repair){
            root=Here.TrimEnd(Path.DirectorySeparatorChar);
            existing=true;page=modify?Page.Repair:Page.Remove;
        }else if(Missing(Here)!=null)page=Page.Missing;
        Render();
    }
    void RefreshField(object sender,EventArgs e){body.Invalidate();}
    protected override void Dispose(bool disposing){
        if(disposing&&pulse!=null){
            pulse.Dispose();
            if(side.BackgroundImage!=null){var image=side.BackgroundImage;side.BackgroundImage=null;image.Dispose();}
            foreach(var c in new Control[]{agree,launch,desktop,menu,target})c.Dispose();
        }
        base.Dispose(disposing);
    }
    string Heading(){
        switch(page){
        case Page.Welcome:return "INSTALL OPENMERCS";
        case Page.Notice:return "LICENCE AND CREDITS";
        case Page.Folder:return "WHERE TO INSTALL";
        case Page.Shortcuts:return "SHORTCUTS";
        case Page.Progress:return removing?"REMOVING":repair?"REPAIRING":existing?"VERIFYING":"INSTALLING";
        case Page.Done:return "OPENMERCS IS INSTALLED";
        case Page.Failed:return retry==Page.Done?"COULD NOT START":removing?"COULD NOT REMOVE":repair?"COULD NOT REPAIR":"COULD NOT INSTALL";
        case Page.Remove:return "REMOVE OPENMERCS";
        case Page.Repair:return "REPAIR OPENMERCS";
        case Page.Removed:return "REMOVED";
        case Page.Repaired:return "REPAIRED";
        case Page.Missing:return "SOME FILES ARE MISSING";
        default:throw new InvalidOperationException();
        }
    }
    void PaintBody(object sender,PaintEventArgs e){
        var g=e.Graphics;
        Tracked(g,Heading(),Title,Color.White,.9f,5,page==Page.Welcome?26:20);
        if(page==Page.Folder){
            if(target.Focused)Box(g,new Rectangle(1,75,344,51),Color.Transparent,Bright,7,2);
            Box(g,new Rectangle(5,79,336,43),Raised,Color.FromArgb(62,63,65));
        }
        if(page==Page.Progress){
            using(var track=new SolidBrush(Color.FromArgb(27,28,30)))
            using(var fill=new SolidBrush(Gold)){
                g.FillRectangle(track,5,91,439,6);
                int x=Math.Max(0,offset-219);
                g.FillRectangle(fill,x+5,91,Math.Min(offset,439)-x,6);
            }
        }
    }
    TextBox ReadOnlyBox(int y,int height,string text,bool error){
        var box=new TextBox{ReadOnly=true,Multiline=true,ScrollBars=ScrollBars.Vertical,BorderStyle=BorderStyle.None,
            Font=Small,ForeColor=Bone,BackColor=error?Color.FromArgb(28,14,14):Raised};
        var border=Put(body,new Panel(),5,y,439,height,"");
        border.BackColor=error?Color.FromArgb(125,40,32):Color.FromArgb(40,41,43);
        var panel=Put(border,new Panel{BackColor=box.BackColor},1,1,437,height-2,"");
        Put(panel,box,12,10,420,height-22,text.Replace("\r\n","\n").Replace("\n","\r\n"));
        box.GotFocus+=(s,e)=>border.BackColor=Bright;
        box.LostFocus+=(s,e)=>border.BackColor=error?Color.FromArgb(125,40,32):Color.FromArgb(40,41,43);
        return box;
    }
    readonly ActionButton another=new ActionButton();
    void Render(string error=null){
        pulse.Stop();
        body.AccessibleName=Heading();
        body.SuspendLayout();
        foreach(var c in new Control[]{agree,launch,desktop,menu,target})body.Controls.Remove(c);
        while(body.Controls.Count>0)body.Controls[0].Dispose();
        side.Invalidate();body.Invalidate();
        back.Enabled=back.Visible=true;back.Text="CANCEL";
        next.Visible=next.Enabled=next.MainAction=true;next.Danger=false;next.Text="CONTINUE";
        another.Visible=false;
        another.Text="CHOOSE ANOTHER FOLDER";another.Width=225;
        back.TabIndex=page==Page.Failed?2:0;next.TabIndex=page==Page.Failed?0:1;another.TabIndex=1;
        int width=133;
        Control focus=next;
        switch(page){
        case Page.Welcome:
            Copy(58,150,"OpenMercs plays MechWarrior 2: Mercenaries on today's computers. It needs your own copy of the original game, which this setup does not contain. You will be asked where it is the first time OpenMercs starts.");
            break;
        case Page.Notice:
            Copy(49,65,Introduction).Font=Small;
            using(var reader=new StreamReader(Assembly.GetExecutingAssembly().GetManifestResourceStream("notice")))
                ReadOnlyBox(117,150,reader.ReadToEnd(),false).AccessibleName="OpenMercs licence and credits";
            Option(agree,283,439,Acknowledgement);
            next.Enabled=agree.Checked;focus=agree;
            break;
        case Page.Folder:
            Copy(52,23,"Install to:");
            body.Controls.Add(target);target.TabIndex=1;target.SetBounds(19,92,310,20);
            var pick=Put(body,new ActionButton(),345,74,104,54,"CHANGE");
            pick.Click+=(s,e)=>{
                using(var dialog=new FolderBrowserDialog()){
                    if(dialog.ShowDialog(this)==DialogResult.OK){
                        string dir=dialog.SelectedPath;
                        target.Text=File.Exists(Path.Combine(dir,"current.json"))||Removed(dir)?dir:Path.Combine(dir,Product);
                    }
                }
            };
            detail=Copy(133,52,"");detail.Font=Data;
            status=Copy(190,148,"");status.ForeColor=Bad;
            target.Text=root;CheckFolder();
            if(!next.Enabled)focus=pick;
            break;
        case Page.Shortcuts:
            Option(desktop,58,439,"A shortcut on the desktop.");
            Option(menu,92,439,"A shortcut in the Start menu.");
            if(existing)Copy(140,90,"Verify installed files and finish registration. You can repair damaged files if verification fails.");
            next.Text=existing?"VERIFY / RESUME":"INSTALL";width=existing?198:120;
            break;
        case Page.Progress:
            next.Visible=next.Enabled=false;
            Copy(52,34,removing?"Removing verified files.":repair?"Repairing.":existing?"Verifying.":"Installing.");
            detail=Copy(106,90,"Checking the destination…");detail.Font=Data;detail.ForeColor=Muted;
            offset=220;pulse.Start();
            back.Visible=back.Enabled=!removing;focus=back;
            break;
        case Page.Done:
            Notice("OpenMercs is installed.");
            Option(launch,112,235,"Start OpenMercs now");
            back.Visible=false;next.Text="FINISH";width=111;
            break;
        case Page.Failed:
            if(!error.Contains("\n")&&TextRenderer.MeasureText(error,Small).Width<395)Notice(error,false,true);
            else ReadOnlyBox(52,error.Split('\n').Length>4?215:135,error,true).AccessibleName="Setup error";
            if(!cancelled)Copy(error.Split('\n').Length>4?284:204,100,retry==Page.Done?"Close the game and launcher before trying again.":"Close the game and launcher before trying again. Your original game and profile are unchanged.");
            back.Text="CLOSE";next.Text="TRY AGAIN";width=130;
            another.Visible=!removing&&!repair&&retry!=Page.Done&&!existing;
            break;
        case Page.Missing:
            ReadOnlyBox(52,330,Missing(Here)??"All the files are here now.",true).AccessibleName="Missing files";
            back.Text="CLOSE";next.Text="CHECK AGAIN";width=150;
            another.Text="OPEN RELEASE PAGE";another.Width=190;another.Visible=true;
            break;
        case Page.Remove:
            Notice("Remove OpenMercs from this computer?",true);
            Copy(110,140,"Setup removes verified game files and shortcuts for this account. Your careers, settings, original game and any files you added will remain.");
            next.MainAction=false;next.Danger=true;next.Text="REMOVE";width=94;focus=back;
            break;
        case Page.Repair:
            Copy(52,150,"Choose the folder containing the signed package for your installed version. Close the game and launcher first. Your careers and settings will remain.");
            next.Text="CHOOSE PACKAGE";width=210;
            break;
        case Page.Removed:
        case Page.Repaired:
            Notice(page==Page.Removed?"OpenMercs was removed.":"OpenMercs was repaired from the signed package.");
            back.Visible=false;next.Text="CLOSE";width=110;
            break;
        }
        next.SetBounds(482-width,next.Danger?11:9,width+10,next.Danger?50:54);
        body.ResumeLayout();focus.Select();
    }
    // Request permission to create a child directory without creating test
    // files in a location the player has only typed into the field.
    [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)]
    static extern Microsoft.Win32.SafeHandles.SafeFileHandle CreateFile(
        string name,uint access,uint share,IntPtr security,uint mode,uint flags,IntPtr template);
    static void CheckWritable(string folder){
        const uint AddDirectory=4, ShareAll=7, OpenExisting=3, BackupSemantics=0x02000000;
        using(var handle=CreateFile(folder,AddDirectory,ShareAll,IntPtr.Zero,OpenExisting,BackupSemantics,IntPtr.Zero)){
            if(handle.IsInvalid)throw new IOException("OpenMercs cannot write to that folder.");
        }
    }
    void ShowSpace(long bytes,long free){
        const double GiB=1073741824.0;
        long needed=checked(bytes*2+67108864);
        detail.Text=String.Format("Needs {0:F2} GiB. {1:F2} GiB free on this drive.",Math.Ceiling(100.0*needed/GiB)/100,Math.Floor(100.0*free/GiB)/100);
        if(!existing&&free<needed){
            status.Text="Not enough room on this drive.";
            next.Enabled=false;
        }else next.Enabled=true;
    }
    void CheckFolder(){
        next.Enabled=false;detail.Text=status.Text="";
        try{
            string path=target.Text;
            if(path.Length<4||!Char.IsLetter(path[0])||path[1]!=':'||!"\\/".Contains(path[2])||path.Contains("\""))
                throw new IOException("Use a full local path such as C:\\Games\\OpenMercs.");
            root=Path.GetFullPath(path).TrimEnd(Path.DirectorySeparatorChar);
            if(root.Length<4)throw new IOException("Choose a folder inside the drive.");
            var drive=new DriveInfo(Path.GetPathRoot(root));
            if(drive.DriveType==DriveType.Network)throw new IOException("Choose a local drive.");
            existing=CheckDestination(root);
            if(Missing(Here)!=null)throw new IOException("Some of the files that belong beside this setup are gone. Start the setup again to see which.");
            long bytes=new DirectoryInfo(Here).GetFiles("windows-x64-*.pack").Sum(f=>f.Length);
            if(!existing)CheckWritable(Path.GetDirectoryName(root));
            if(Directory.Exists(root))CheckWritable(root);
            ShowSpace(bytes,drive.AvailableFreeSpace);
        }catch(Exception e){status.Text=e.Message;}
    }

    // What the release has for Windows beside this setup, by the list in the
    // package itself, and what of it is not in a folder. A setup got alone has
    // no list either: then the kinds of file are named, never a number, which
    // changes from version to version.
    const string ReleasePage="https://github.com/Alopexus/OpenMercs/releases";
    sealed class Part { public string Name,Sum; public long Size; }
    static Part[] Parts(string dir){
        var list=Path.Combine(dir,"windows-x64.json");
        if(!Plain(list)||new FileInfo(list).Length>64<<20)return new Part[0];
        // The parts alone have a name; the signature is the helper's to check.
        return System.Text.RegularExpressions.Regex.Matches(File.ReadAllText(list),@"\{[^{}\[\]]*\}").Cast<System.Text.RegularExpressions.Match>()
            .Select(m=>new Part{Name=Field(m.Value,"name"),Sum=Field(m.Value,"sha256"),Size=Whole(Field(m.Value,"size"))})
            .Where(p=>System.Text.RegularExpressions.Regex.IsMatch(p.Name,@"^windows-x64-\d{4,6}\.pack$")).ToArray();
    }
    static string Field(string row,string name){
        return System.Text.RegularExpressions.Regex.Match(row,"\""+name+"\"\\s*:\\s*\"?([A-Za-z0-9._-]+)").Groups[1].Value;
    }
    static long Whole(string digits){long n;return long.TryParse(digits,out n)?n:-1;}
    static string Missing(string dir){
        var parts=Parts(dir);
        var gone=new[]{Bootstrap,"windows-x64.json","windows-x64.sig"}.Where(f=>!Plain(Path.Combine(dir,f))&&(f!=Bootstrap||Same(dir,Here)))
            .Concat(parts.Where(p=>!Plain(Path.Combine(dir,p.Name))).Select(p=>p.Name)).ToList();
        if(parts.Length==0&&!gone.Contains("windows-x64.json"))gone.Add("windows-x64.json (this one cannot be read)");
        if(parts.Length==0)gone.Add("every file named windows-x64- and a number, ending in .pack");
        var cut=parts.Where(p=>Plain(Path.Combine(dir,p.Name))&&new FileInfo(Path.Combine(dir,p.Name)).Length!=p.Size).Select(p=>p.Name).ToList();
        if(gone.Count==0&&cut.Count==0)return null;
        return "The setup needs the other Windows files of the same version beside it.\n"
            +(gone.Count==0?"":"\nMISSING\n"+String.Join("\n",gone)+"\n")
            +(cut.Count==0?"":"\nNOT COMPLETE, OR OF ANOTHER VERSION\n"+String.Join("\n",cut)+"\n")
            +"\nDownload them from the release page, put them in the same folder as this setup, and keep their names:\n"+ReleasePage
            +"\n\nThe folder looked in:\n"+dir;
    }
    // The packs whose bytes are not the release's, looked for only once the
    // helper has refused the package: it says that one is wrong, not which.
    static string Damaged(string dir){
        var bad=Parts(dir).Where(p=>Plain(Path.Combine(dir,p.Name))
            &&!Same(BitConverter.ToString(Digest(Path.Combine(dir,p.Name))).Replace("-",""),p.Sum)).Select(p=>p.Name).ToList();
        return bad.Count==0?null:"Some of the setup's files are damaged. Nothing was installed.\n\nDAMAGED\n"+String.Join("\n",bad)
            +"\n\nDownload them again from the release page into the same folder, in place of the old ones:\n"+ReleasePage;
    }
    static void RunWithPackage(string helper,string args,string dir){
        try{RunHelper(helper,args);}
        catch(IOException){
            string said=null;
            try{said=Damaged(dir);}catch(IOException){}
            if(said!=null)throw new IOException(said);
            throw;
        }
    }
    static string Quote(string p){return "\""+p.TrimEnd(Path.DirectorySeparatorChar)+"\"";}
    static bool Same(string a,string b){return String.Equals(a,b,StringComparison.OrdinalIgnoreCase);}
    static bool Plain(string file){
        return File.Exists(file)&&(File.GetAttributes(file)&FileAttributes.ReparsePoint)==0;
    }
    static byte[] Digest(string file){
        using(var hash=System.Security.Cryptography.SHA256.Create())
        using(var stream=File.OpenRead(file))return hash.ComputeHash(stream);
    }
    static bool Matches(string file,string source){
        return Plain(file)&&Plain(source)&&new FileInfo(file).Length==new FileInfo(source).Length&&Digest(file).SequenceEqual(Digest(source));
    }
    static bool Removed(string dir){
        var marker=Path.Combine(dir,Marker);
        var expected=Encoding.ASCII.GetBytes("OpenMercs review 1");
        return Plain(marker)&&new FileInfo(marker).Length==expected.Length&&File.ReadAllBytes(marker).SequenceEqual(expected);
    }
    static bool CheckDestination(string dir){
        if(File.Exists(dir)||!Directory.Exists(Path.GetDirectoryName(dir)))throw new IOException("Use a folder inside an existing directory.");
        if(!Directory.Exists(dir))return false;
        if((File.GetAttributes(dir)&FileAttributes.ReparsePoint)!=0)throw new IOException("Choose a local folder without links.");
        if(Plain(Path.Combine(dir,"current.json"))&&Plain(Path.Combine(dir,Bootstrap)))return true;
        if(!Leftover(dir))throw new IOException("Use a new folder. Setup leaves added files in place.");
        return false;
    }
    // The removed state, exactly: a plain folder holding the removal marker and
    // nothing but what removal leaves (the marker, the setup, the bootstrap and
    // a writer lock), each a plain file. With no current.json and no slot there
    // is no installation left for the old setup or bootstrap to protect.
    static bool Leftover(string dir){
        var allowed=new[]{Marker,Bootstrap,InstalledName,"writer.lock"};
        return Directory.Exists(dir)&&(File.GetAttributes(dir)&FileAttributes.ReparsePoint)==0&&Removed(dir)
            &&Directory.EnumerateFileSystemEntries(dir).All(f=>Plain(f)&&allowed.Contains(Path.GetFileName(f),StringComparer.OrdinalIgnoreCase));
    }
    // A setup of another build puts its own setup and bootstrap in place of the
    // ones removal left, then installs as into a new folder. While a writer
    // lock stands it changes nothing, and the helper's own lock check refuses.
    void ClearLeftovers(){
        if(existing||!Leftover(root)||File.Exists(Path.Combine(root,"writer.lock")))return;
        foreach(var pair in new[]{new[]{InstalledName,Application.ExecutablePath},new[]{Bootstrap,Path.Combine(Here,Bootstrap)}}){
            var file=Path.Combine(root,pair[0]);
            if(File.Exists(file)&&!Matches(file,pair[1]))File.Delete(file);
        }
    }
    static string Link(Environment.SpecialFolder f){
        var dir=Environment.GetFolderPath(f);
        if(String.IsNullOrEmpty(dir))throw new IOException("Shortcut folder unavailable. Clear the shortcut option and retry.");
        return Path.Combine(dir,Product+".lnk");
    }
    enum LinkAction { Check, Create, Remove }
    void Shortcut(Environment.SpecialFolder f,LinkAction action){
        var file=Link(f);
        if(action==LinkAction.Remove&&!File.Exists(file))return;
        if(!Directory.Exists(Path.GetDirectoryName(file))||Directory.Exists(file))throw new IOException("Shortcut location unavailable. Clear the option and retry.");
        bool present=File.Exists(file);

        dynamic shell=Activator.CreateInstance(Type.GetTypeFromProgID("WScript.Shell",true));
        string program=Path.Combine(root,Bootstrap);
        if(present){
            if(Plain(file)&&existing){
                dynamic old=shell.CreateShortcut(file);
                if(Same((string)old.TargetPath,program)&&(string)old.Arguments=="start"&&Same((string)old.WorkingDirectory,root)){
                    if(action==LinkAction.Remove)File.Delete(file);
                    return;
                }
            }
            if(action!=LinkAction.Remove)throw new IOException("Shortcut already exists. Clear the option and retry.\n"+file);
        }else if(action==LinkAction.Create){
            // Move without replacement if another shortcut appeared since preflight.
            string temp=Path.Combine(Path.GetDirectoryName(file),Guid.NewGuid().ToString("N")+".lnk");
            dynamic shortcut=shell.CreateShortcut(temp);
            shortcut.TargetPath=program;shortcut.Arguments="start";shortcut.WorkingDirectory=root;
            shortcut.Save();
            try{File.Move(temp,file);}finally{if(File.Exists(temp))File.Delete(temp);}
        }
    }
    void CheckKey(RegistryKey key){
        if(key==null)return;
        // Retry after an interruption between CreateSubKey and the first SetValue.
        if(existing&&key.ValueCount==0&&key.SubKeyCount==0&&Matches(Path.Combine(root,InstalledName),Application.ExecutablePath))return;
        if(!Same(key.GetValue("InstallLocation") as string,root)
            || (!existing&&!Removed(root))
            || (key.GetValue("DisplayName")!=null&&!Same(key.GetValue("DisplayName") as string,Product))
            || (key.GetValue("UninstallString")!=null&&!Same(key.GetValue("UninstallString") as string,Quote(Path.Combine(root,InstalledName))+" --remove")))
            throw new IOException("Another installation is registered. Choose its folder to resume or repair.");
    }
    void Preflight(bool desk,bool start){
        using(var key=Registry.CurrentUser.OpenSubKey(Key))CheckKey(key);
        if(removing)return;
        if(existing!=CheckDestination(root))throw new IOException("The destination changed. Restart setup.");
        var missing=Missing(package);
        if(missing!=null)throw new IOException(missing);
        var installed=Path.Combine(root,InstalledName);
        // In a removed folder the old setup and bootstrap guard nothing; ClearLeftovers replaces them.
        bool left=!existing&&Leftover(root);
        if(Directory.Exists(installed)||(!left&&File.Exists(installed)&&!Matches(installed,Application.ExecutablePath)))
            throw new IOException("Another version of OpenMercs is installed here: update it from the launcher, or remove it before running this setup.");
        var helper=Path.Combine(root,Bootstrap);
        if(!left&&(existing||File.Exists(helper))&&!Matches(helper,Path.Combine(Here,Bootstrap)))throw new IOException("Use the setup matching the installed bootstrap.");
        if(desk)Shortcut(Environment.SpecialFolder.DesktopDirectory,LinkAction.Check);
        if(start)Shortcut(Environment.SpecialFolder.Programs,LinkAction.Check);
    }
    void Register(bool desk,bool start){
        var installed=Path.Combine(root,InstalledName);
        if(removing){
            using(var key=Registry.CurrentUser.OpenSubKey(Key)){
                if(key==null)return;
                CheckKey(key);
                Shortcut(Environment.SpecialFolder.DesktopDirectory,LinkAction.Remove);
                Shortcut(Environment.SpecialFolder.Programs,LinkAction.Remove);
            }
            Registry.CurrentUser.DeleteSubKey(Key,false);return;
        }
        if(!File.Exists(installed)){
            var temp=Path.Combine(root,Guid.NewGuid().ToString("N")+".tmp");
            using(var source=File.OpenRead(Application.ExecutablePath))
            using(var output=new FileStream(temp,FileMode.CreateNew,FileAccess.Write,FileShare.None)){
                source.CopyTo(output);output.Flush(true);
            }
            try{File.Move(temp,installed);}finally{if(File.Exists(temp))File.Delete(temp);}
        }
        if(!Matches(installed,Application.ExecutablePath))throw new IOException("Setup file changed.");
        using(var key=Registry.CurrentUser.CreateSubKey(Key)){
            if(key.ValueCount!=0)CheckKey(key);
            key.SetValue("InstallLocation",root);
            key.SetValue("UninstallString",Quote(installed)+" --remove");
            key.SetValue("ModifyPath",Quote(installed)+" --repair");
            key.SetValue("DisplayName",Product);
        }
        if(desk)Shortcut(Environment.SpecialFolder.DesktopDirectory,LinkAction.Create);
        if(start)Shortcut(Environment.SpecialFolder.Programs,LinkAction.Create);
    }
    static void RunHelper(string dir,string args){
        using(var p=Process.Start(new ProcessStartInfo(Path.Combine(dir,Bootstrap),args){
                WorkingDirectory=dir,UseShellExecute=false,CreateNoWindow=true,RedirectStandardError=true})){
            string error=p.StandardError.ReadToEnd();p.WaitForExit();
            if(p.ExitCode!=0)throw new IOException(String.IsNullOrWhiteSpace(error)?"Verification helper failed.":error);
        }
    }
    // Once the helper starts writing, let it finish its transaction. Killing it
    // between journal and slot changes would leave an ambiguous installation.
    void BeginWrite(string message){
        if(cancelled)throw new OperationCanceledException("Cancelled before making changes.");
        back.Visible=back.Enabled=false;detail.Text=message;
    }
    async void Advance(){
        if(busy||!next.Enabled)return;
        if(page==Page.Missing){
            if(Missing(Here)==null)page=Page.Welcome;
            Render();return;
        }
        if(page==Page.Failed){
            page=retry;
            if(page==Page.Repair){Render();return;}
        }
        if(page<Page.Shortcuts){page++;Render();return;}
        if(page==Page.Removed||page==Page.Repaired){Close();return;}
        retry=page;
        if(page==Page.Done){
            try{
                if(launch.Checked)Process.Start(Path.Combine(root,Bootstrap),"start");
                Close();
            }catch(Exception e){page=Page.Failed;Render(e.Message);}
            return;
        }
        if(page==Page.Repair){
            using(var dialog=new FolderBrowserDialog()){
                if(dialog.ShowDialog(this)!=DialogResult.OK)return;
                package=dialog.SelectedPath;
            }
        }
        await Execute();
    }
    async Task Execute(){
        var desk=desktop.Checked&&!repair;var start=menu.Checked&&!repair;
        busy=true;cancelled=false;
        try{
            page=Page.Progress;Render();
            using(var gate=new System.Threading.Mutex(false,@"Local\OpenMercsReviewSetup")){
                try{if(!gate.WaitOne(0))throw new IOException("Another setup is running.");}
                catch(System.Threading.AbandonedMutexException){}
                try{
                    await Task.Run(()=>Preflight(desk,start));
                    if(removing){
                        BeginWrite("Removing verified program files…");
                        if(!Removed(root)||File.Exists(Path.Combine(root,"current.json")))await Task.Run(()=>RunHelper(root,"remove"));
                    }else if(repair){
                        BeginWrite("Verifying and restoring the signed package…");
                        await Task.Run(()=>RunWithPackage(root,"repair "+Quote(package),package));
                    }else if(existing){
                        if(cancelled)throw new OperationCanceledException("Verification cancelled.");
                        detail.Text="Checking installed files…";
                        bool restore=false;
                        try{await Task.Run(()=>RunHelper(root,"verify"));}
                        catch(IOException e){
                            if(cancelled)throw new OperationCanceledException("Verification cancelled.");
                            if(MessageBox.Show(this,e.Message+"\n\nRepair using the signed package beside this setup?",Text,MessageBoxButtons.YesNo,MessageBoxIcon.Warning,MessageBoxDefaultButton.Button2)!=DialogResult.Yes)throw;
                            restore=true;
                        }
                        if(restore){
                            BeginWrite("Verifying and restoring the signed package…");
                            await Task.Run(()=>RunWithPackage(root,"repair "+Quote(package),package));
                        }
                    }else{
                        BeginWrite("Verifying and installing the signed package…");
                        await Task.Run(()=>{ClearLeftovers();RunWithPackage(Here,"install "+Quote(Here)+" "+Quote(root),Here);});
                        existing=true;
                    }
                    BeginWrite(removing?"Removing shortcuts…":"Finishing setup…");
                    await Task.Run(()=>Register(desk,start));
                }finally{gate.ReleaseMutex();}
            }
            page=removing?Page.Removed:repair?Page.Repaired:Page.Done;Render();
        }catch(Exception e){
            page=Page.Failed;Render(e.Message);
        }
        finally{busy=false;}
    }
    [STAThread] static void Main(string[] args){
        Application.EnableVisualStyles();Application.SetCompatibleTextRenderingDefault(false);
        using(var window=new Setup(args.Length==1&&args[0]=="--remove",args.Length==1&&args[0]=="--repair")){
            if(args.Length==2&&args[0]=="--snapshot"){
                window.ShowInTaskbar=false;window.Opacity=0;
                window.StartPosition=FormStartPosition.Manual;window.Location=new Point(-10000,-10000);
                window.Show();window.PerformLayout();window.Refresh();
                using(var shot=new Bitmap(window.Width,window.Height)){window.DrawToBitmap(shot,window.BoundsAtOrigin());shot.Save(args[1],System.Drawing.Imaging.ImageFormat.Png);}
                window.Hide();
                return;
            }
            Application.Run(window);
        }
    }
    Rectangle BoundsAtOrigin(){return new Rectangle(0,0,Width,Height);}
}
