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
    enum Page { Welcome, Notice, Folder, Shortcuts, Progress, Done, Failed, Remove, Repair, Removed, Repaired, Files, Stopping, Stopped, Installed }
    Page page, retry;
    bool busy, removing, existing, repair, cancelled;
    // The release comes from GitHub and not from a folder; the helper fetches
    // it and can still be stopped; what a stop was to do with what has arrived.
    bool download, stoppable;
    string stopped;
    Release latest;
    Process asking, fetching;
    // The player's own files: what the helper found in their folder, and that
    // folder again when a download is to take from it what is whole.
    Found files;
    string own;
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
    Label status, detail, doing, pace;
    double part=-1;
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
        int current=page==Page.Failed?(retry==Page.Folder?2:4):page==Page.Files?0:page==Page.Stopping||page==Page.Stopped?4:page==Page.Installed?2:(int)page;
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
            if(another.Text==Mine){ChooseFiles();return;}
            if(page==Page.Files){
                if(another.Text==Again)Examine(package);
                else{own=null;FromGitHub();if(page!=Page.Installed)page=Page.Notice;Render();}
                return;
            }
            if(page==Page.Stopping){Order("cancel");return;}
            if(page==Page.Repair){ChoosePackage();return;}
            if(another.Text==Delete){DeleteDownload();return;}
            page=Page.Folder;Render();
        };
        AcceptButton=next;CancelButton=back;
        FormClosing+=(s,e)=>{
            // The helper keeps what has arrived when this program ends.
            if(!busy||stoppable&&e.CloseReason==CloseReason.WindowsShutDown)return;
            e.Cancel=true;
            if(stoppable&&page==Page.Progress){page=Page.Stopping;Render();}
        };
        back.Click+=(s,e)=>{
            if(!busy){Close();return;}
            if(page==Page.Stopping){Order("pause");return;}
            if(stoppable){page=Page.Stopping;Render();return;}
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
        }else if(Alone(Here))FromGitHub();
        else if(!Complete(Here)){
            page=Page.Files;
            Shown+=(s,e)=>{if(page==Page.Files&&files==null)Examine(Here);};
        }
        Render();
    }
    // A setup downloaded by itself. It goes on with a download that is already
    // there, and does nothing where OpenMercs is installed.
    void FromGitHub(){
        download=true;page=Page.Welcome;
        try{
            var begun=Plain(Begun)?File.ReadAllText(Begun):"";
            if(begun.Length>3&&Path.IsPathRooted(begun)&&Directory.Exists(Kept(begun)))root=begun;
            using(var key=Registry.CurrentUser.OpenSubKey(Key)){
                var installed=key==null?null:key.GetValue("InstallLocation") as string;
                if(!String.IsNullOrEmpty(installed)&&File.Exists(Path.Combine(installed,"current.json"))){
                    root=installed.TrimEnd(Path.DirectorySeparatorChar);existing=true;page=Page.Installed;
                }
            }
        }catch(IOException){}catch(ArgumentException){}catch(UnauthorizedAccessException){}
    }
    void RefreshField(object sender,EventArgs e){body.Invalidate();}
    protected override void Dispose(bool disposing){
        if(disposing&&pulse!=null){
            pulse.Dispose();
            PutAway();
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
        case Page.Failed:return retry==Page.Folder?"COULD NOT GET THE RELEASE":retry==Page.Done||retry==Page.Installed?"COULD NOT START":removing?"COULD NOT REMOVE":repair?"COULD NOT REPAIR":"COULD NOT INSTALL";
        case Page.Remove:return "REMOVE OPENMERCS";
        case Page.Repair:return "REPAIR OPENMERCS";
        case Page.Removed:return "REMOVED";
        case Page.Repaired:return "REPAIRED";
        case Page.Files:return files==null?"LOOKING AT YOUR FILES":files.Whole?"YOUR FILES ARE COMPLETE":files.State=="none"?"NO FILES FOUND":"SOME FILES ARE MISSING";
        case Page.Stopping:return "STOP THE DOWNLOAD?";
        case Page.Stopped:return "DOWNLOAD STOPPED";
        case Page.Installed:return "ALREADY INSTALLED";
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
        if(page==Page.Progress||page==Page.Files&&files==null){
            using(var track=new SolidBrush(Color.FromArgb(27,28,30)))
            using(var fill=new SolidBrush(Gold)){
                g.FillRectangle(track,5,91,439,6);
                if(part>=0){g.FillRectangle(fill,5,91,(int)(439*Math.Min(1,part)),6);return;}
                int x=Math.Max(0,offset-219);
                g.FillRectangle(fill,x+5,91,Math.Min(offset,439)-x,6);
            }
        }
    }
    TextBox ReadOnlyBox(int y,int height,string text,bool error){
        var box=new TextBox{ReadOnly=true,Multiline=true,BorderStyle=BorderStyle.None,
            Font=Small,ForeColor=Bone,BackColor=error?Color.FromArgb(28,14,14):Raised};
        var border=Put(body,new Panel(),5,y,439,height,"");
        border.BackColor=error?Color.FromArgb(125,40,32):Color.FromArgb(40,41,43);
        var panel=Put(border,new Panel{BackColor=box.BackColor},1,1,437,height-2,"");
        if(TextRenderer.MeasureText(text,Small,new Size(400,0),TextFormatFlags.WordBreak).Height>height-26)box.ScrollBars=ScrollBars.Vertical;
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
        CancelButton=page==Page.Stopping?next:back;
        back.Width=103;
        back.TabIndex=page==Page.Failed?2:0;next.TabIndex=page==Page.Failed?0:1;another.TabIndex=1;
        int width=133;
        Control focus=next;
        switch(page){
        case Page.Welcome:
            Copy(58,150,"OpenMercs plays MechWarrior 2: Mercenaries on today's computers. It needs your own copy of the original game, which this setup does not contain. You will be asked where it is the first time OpenMercs starts.");
            if(download)Copy(168,120,Arrived(root)>0?"Part of the download is already here. This setup carries on where it stopped, checks every file and installs OpenMercs."
                :"This setup downloads the latest release from GitHub, checks every file and installs it. If the download breaks off, it carries on where it stopped.");
            if(download){another.Text=Mine;another.Width=175;another.Visible=true;}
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
            if(download)Look();
            break;
        case Page.Shortcuts:
            Option(desktop,58,439,"A shortcut on the desktop.");
            Option(menu,92,439,"A shortcut in the Start menu.");
            if(existing)Copy(140,90,"Verify installed files and finish registration. You can repair damaged files if verification fails.");
            next.Text=existing?"VERIFY / RESUME":"INSTALL";width=existing?198:120;
            break;
        case Page.Progress:
            next.Visible=next.Enabled=false;
            doing=Copy(52,34,removing?"Removing verified files.":repair?"Repairing.":existing?"Verifying.":"Installing.");
            detail=Copy(106,20,"Checking the destination…");detail.Font=Data;detail.ForeColor=Muted;
            pace=Copy(128,20,"");pace.Font=Data;pace.ForeColor=Muted;
            part=-1;offset=220;pulse.Start();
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
            if(download&&!existing||retry==Page.Folder){
                Copy(204,46,"Your original game and your careers are unchanged.");
                if(!repair&&!existing){
                    Copy(262,46,"If you have downloaded OpenMercs' files yourself, the setup can use those.");
                    var mine=Put(body,new ActionButton(),0,314,185,50,Mine);
                    mine.Click+=(s,e)=>ChooseFiles();
                }
            }
            else if(!cancelled)Copy(error.Split('\n').Length>4?284:204,100,retry==Page.Done||retry==Page.Installed?"Close the game and launcher before trying again.":"Close the game and launcher before trying again. Your original game and profile are unchanged.");
            back.Text="CLOSE";next.Text="TRY AGAIN";width=130;
            another.Visible=!removing&&!repair&&retry!=Page.Done&&retry!=Page.Folder&&!existing;
            if(download&&Arrived(root)>0){another.Visible=true;another.Text=Delete;another.Width=190;}
            break;
        case Page.Files:
            if(files==null){
                Copy(52,34,"Checking what is in them, not only their names.");
                detail=Copy(106,20,"");detail.Font=Data;detail.ForeColor=Muted;
                next.Visible=next.Enabled=false;focus=back;
                part=-1;offset=220;pulse.Start();
                break;
            }
            var folder=Copy(62,40,package.TrimEnd(Path.DirectorySeparatorChar));folder.Font=Data;folder.Width=330;folder.ForeColor=Muted;
            var change=Put(body,new ActionButton(),345,52,104,54,"CHANGE");
            change.Click+=(s,e)=>ChooseFiles();
            ReadOnlyBox(116,280,files.Words,!files.Whole).AccessibleName="What was found";
            back.Text="CLOSE";
            if(files.Whole){
                another.Text="DOWNLOAD THE LATEST";another.Width=205;another.Visible=files.Age!="same";
            }else if(files.Latest==null){next.Text=Again;width=150;}
            else{
                another.Text=Again;another.Width=130;another.Visible=true;
                next.Text=files.Have>0?"DOWNLOAD THE REST":"DOWNLOAD THE LATEST";width=files.Have>0?210:225;
            }
            break;
        case Page.Stopping:
            Copy(58,130,"The download goes on until you choose. If you keep what has arrived, you can carry on later: start this setup again and choose the same folder. If you delete it, nothing of it stays on this computer.");
            Copy(190,23,"It is kept in:");
            var where=Copy(216,80,Kept(root));where.Font=Data;where.ForeColor=Muted;
            back.Text="STOP AND KEEP";back.Width=148;another.Text="STOP AND DELETE";another.Width=160;another.Visible=true;next.Text="GO ON";width=100;
            break;
        case Page.Stopped:
            long here=Arrived(root);
            if(here==0){
                Copy(58,60,"The download was deleted. Nothing was installed.");
                next.Text="START AGAIN";width=150;
            }else{
                Copy(58,110,Amount(here)+" has arrived and is kept. Carry on now, or start this setup again later and choose the same folder. It goes away by itself once OpenMercs is installed.");
                Copy(170,23,"It is kept in:");
                var at=Copy(196,80,Kept(root));at.Font=Data;at.ForeColor=Muted;
                next.Text="CARRY ON";width=125;
                another.Text=Delete;another.Width=190;another.Visible=true;
            }
            back.Text="CLOSE";
            break;
        case Page.Installed:
            Copy(58,130,"OpenMercs is already on this computer, and this setup changes nothing there. Start it: its UPDATES page brings new versions. To repair or remove it, use the installed apps in Windows' settings.");
            Copy(190,23,"It is installed in:");
            var place=Copy(216,80,root);place.Font=Data;place.ForeColor=Muted;
            back.Text="CLOSE";next.Text="START OPENMERCS";width=190;
            break;
        case Page.Remove:
            Notice("Remove OpenMercs from this computer?",true);
            Copy(110,140,"Setup removes verified game files and shortcuts for this account. Your careers, settings, original game and any files you added will remain.");
            next.MainAction=false;next.Danger=true;next.Text="REMOVE";width=94;focus=back;
            break;
        case Page.Repair:
            Copy(52,190,"Close the game and launcher first. DOWNLOAD fetches the installed version from GitHub again, checks it and puts it in place of the damaged one. If you still have the signed package of your installed version, CHOOSE PACKAGE uses its folder instead. Your careers and settings will remain.");
            another.Text="CHOOSE PACKAGE";another.Width=170;another.Visible=true;
            next.Text="DOWNLOAD";width=140;
            break;
        case Page.Removed:
        case Page.Repaired:
            Notice(page==Page.Removed?"OpenMercs was removed.":download?"OpenMercs was repaired.":"OpenMercs was repaired from the signed package.");
            back.Visible=false;next.Text="CLOSE";width=110;
            break;
        }
        another.Left=back.Right-2;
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
    // The packs and the unpacked files are on the drive together at the end.
    void ShowDownload(long here,long free){
        // What comes from the player's files is copied, and needs room too.
        long needed=latest.Size*2-here+67108864,yours=own==null||files==null?0:files.Have;
        detail.Text="OpenMercs "+latest.Version+". "+(yours>0?Amount(latest.Size)+" in all, "+Amount(yours)+" of it copied from your files":Amount(latest.Size)+" to download")
            +(here>0?", "+Amount(here)+" already here":"")
            +". Installing needs "+Amount(needed)+" free on this drive, which has "+Amount(free)+".";
        next.Enabled=free>=needed;
        if(free<needed)status.Text="Not enough room on this drive. Make room, or choose a folder on another drive.";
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
            if(download){
                if(existing){detail.Text="OpenMercs is installed here.";next.Enabled=true;return;}
                CheckWritable(Path.GetDirectoryName(root));
                if(Directory.Exists(root))CheckWritable(root);
                if(latest==null)detail.Text="Asking GitHub for the latest release…";
                else ShowDownload(Math.Min(latest.Size,Arrived(root,latest.Id)),drive.AvailableFreeSpace);
                return;
            }
            if(files==null&&!Complete(package))throw new IOException("Some of the files that belong beside this setup are gone. Start the setup again to see which.");
            long bytes=files!=null?files.Size:new DirectoryInfo(package).GetFiles("windows-x64-*.pack").Sum(f=>f.Length);
            if(!existing)CheckWritable(Path.GetDirectoryName(root));
            if(Directory.Exists(root))CheckWritable(root);
            ShowSpace(bytes,drive.AvailableFreeSpace);
        }catch(Exception e){status.Text=e.Message;}
    }

    // The helper this setup carries, in a folder of this run alone and held
    // open, so that nothing can put another in its place while it is used.
    static string carried;
    static FileStream hold;
    static string Carried(){
        if(carried!=null)return carried;
        var dir=Path.Combine(Path.GetTempPath(),"OpenMercs-Setup-"+Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(dir);
        var file=Path.Combine(dir,Bootstrap);
        using(var inside=Assembly.GetExecutingAssembly().GetManifestResourceStream("verifier")){
            using(var output=new FileStream(file,FileMode.CreateNew,FileAccess.Write,FileShare.None)){inside.CopyTo(output);output.Flush(true);}
            hold=new FileStream(file,FileMode.Open,FileAccess.Read,FileShare.Read);
            inside.Position=0;
            using(var sum=System.Security.Cryptography.SHA256.Create())
                if(!sum.ComputeHash(inside).SequenceEqual(sum.ComputeHash(hold)))throw new IOException("The setup's own verifier was changed while it was written. Nothing was installed.");
        }
        return carried=dir;
    }
    void PutAway(){
        // A question still open ends when nobody waits for the answer.
        try{if(asking!=null)asking.StandardInput.Close();}catch(Exception){}
        if(carried==null)return;
        hold.Dispose();
        for(int i=0;i<20;i++){
            try{File.Delete(Path.Combine(carried,Bootstrap));Directory.Delete(carried);break;}
            catch(IOException){}catch(UnauthorizedAccessException){}
            System.Threading.Thread.Sleep(100);
        }
        carried=null;
    }
    // Where the helper keeps a download until all of it is installed, and how
    // much of it is there, of one release or of any.
    static string Kept(string dir){return Path.Combine(Path.GetDirectoryName(dir),"."+Path.GetFileName(dir)+"-download");}
    static long Arrived(string dir,string release=null){
        try{
            var kept=Kept(dir);
            return !Directory.Exists(kept)?0:Directory.GetDirectories(kept).Where(d=>release==null||Same(Path.GetFileName(d),release))
                .SelectMany(d=>new DirectoryInfo(d).GetFiles("*.pack")).Sum(f=>f.Length);
        }catch(IOException){return 0;}catch(UnauthorizedAccessException){return 0;}
    }
    // Decimal units, as the release page counts.
    static string Amount(long bytes){
        var c=System.Globalization.CultureInfo.InvariantCulture;
        return bytes<1000000?(bytes/1e3).ToString("F0",c)+" KB":bytes<1000000000?(bytes/1e6).ToString("F1",c)+" MB":(bytes/1e9).ToString("F2",c)+" GB";
    }
    const string Delete="DELETE DOWNLOAD";
    // The folder of a download under way, for a setup started again.
    static string Begun{get{return Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),Registration+"-download.txt");}}
    const string Mine="I HAVE THE FILES", Again="CHECK AGAIN";
    // What the helper says of a folder: a complete release, part of one or
    // nothing, and how much of the latest release is there.
    sealed class Found {
        public string State,Version,Age,Words; public long Size,Have; public Release Latest;
        public bool Whole{get{return State=="complete";}}
    }
    static Found Read(System.Collections.Generic.List<string> lines){
        var found=new Found();
        foreach(var line in lines){
            var words=line.Split(' ');
            if(words[0]=="FILES"&&words.Length==5){found.State=words[1];found.Version=words[2];found.Size=Whole(words[3]);found.Age=words[4];}
            if(words[0]=="LATEST"&&words.Length==5){found.Latest=new Release{Version=words[1],Size=Whole(words[2]),Id=words[3]};found.Have=Whole(words[4]);}
        }
        if(found.State==null)throw new IOException("The folder could not be looked at.");
        found.Words=String.Join("\n",lines.Where(l=>l.StartsWith("SAY ")).Select(l=>l.Substring(4)));
        return found;
    }
    // A drive's own folder keeps its meaning: "E:" alone would be another.
    static string Source(string dir){return Quote(Path.Combine(dir,"."));}
    Found Survey(string dir,Action<string> heard){
        var lines=new System.Collections.Generic.List<string>();
        bool done=Follow(Carried(),"survey "+Source(dir)+" --progress --attended",p=>asking=p,line=>{if(line.StartsWith(Report))heard(line);else lines.Add(line);});
        asking=null;
        return done?Read(lines):null;
    }
    void ChooseFiles(){
        if(busy||asking!=null)return;
        using(var dialog=new FolderBrowserDialog{Description="Choose the folder with the OpenMercs files you have downloaded."}){
            if(dialog.ShowDialog(this)==DialogResult.OK)Examine(dialog.SelectedPath);
        }
    }
    async void Examine(string dir){
        if(asking!=null)return;
        files=null;own=null;package=dir;download=false;page=Page.Files;Render();
        try{
            var found=await Task.Run(()=>Survey(dir,line=>{
                try{BeginInvoke(new Action(()=>{
                    if(page!=Page.Files||files!=null||IsDisposed)return;
                    long total=Whole(Field(line,"total"));
                    pulse.Stop();part=total>0?(double)Whole(Field(line,"done"))/total:0;
                    detail.Text=(int)(part*100)+"%  ·  "+Said(line);
                    body.Invalidate(new Rectangle(5,91,439,6));
                }));}catch(InvalidOperationException){}
            }));
            if(IsDisposed||found==null)return;
            files=found;latest=found.Latest;Render();
        }catch(Exception e){
            asking=null;
            if(IsDisposed)return;
            files=new Found{State="part",Words=Said(e)};Render();
        }
    }
    static string Said(string report){return System.Text.RegularExpressions.Regex.Match(report,"\"words\":\"([^\"]*)\"").Groups[1].Value;}
    sealed class Release { public string Version,Id; public long Size; }
    static Release Latest(string answer){
        var words=answer.Trim().Split(' ');
        long size;
        if(words.Length!=4||words[0]!="LATEST"||!long.TryParse(words[2],out size))throw new IOException("GitHub's answer could not be read. Try again later.");
        return new Release{Version=words[1],Size=size,Id=words[3]};
    }
    Release Ask(){
        string answer="";
        Follow(Carried(),"latest --attended",p=>asking=p,line=>answer=line);
        asking=null;
        return Latest(answer);
    }
    async void Look(){
        if(asking!=null||latest!=null||existing)return;
        try{
            latest=await Task.Run(()=>Ask());
        }catch(Exception e){
            asking=null;
            if(IsDisposed||page!=Page.Folder)return;
            retry=Page.Folder;page=Page.Failed;Render(Said(e));return;
        }
        if(!IsDisposed&&page==Page.Folder){CheckFolder();if(next.Enabled&&!target.Focused)next.Select();}
    }
    // The helper with its reports, as they come. False when it was stopped.
    static bool Follow(string dir,string args,Action<Process> started,Action<string> heard){
        using(var p=new Process{StartInfo=Start(dir,args)}){
            p.StartInfo.RedirectStandardInput=p.StartInfo.RedirectStandardOutput=true;
            p.StartInfo.StandardOutputEncoding=Encoding.UTF8;
            p.Start();started(p);
            var error=p.StandardError.ReadToEndAsync();
            string line;
            while((line=p.StandardOutput.ReadLine())!=null)heard(line);
            p.WaitForExit();
            if(p.ExitCode==11)return false;
            if(p.ExitCode!=0)throw new IOException(error.Result.Trim().Length==0?"The setup's helper program was ended. What has arrived is kept: try again to carry on.":Told(error.Result));
            return true;
        }
    }
    const string Report="OPENMERCS-PROGRESS/1 ";
    void Heard(string line){
        if(!line.StartsWith(Report))return;
        try{BeginInvoke(new Action(()=>Show(Field(line,"stage"),Field(line,"version"),Whole(Field(line,"done")),Whole(Field(line,"total")),
            Said(line))));}
        catch(InvalidOperationException){}
    }
    void Show(string stage,string version,long done,long total,string words){
        if(!busy)return;
        if(stage=="unpack"&&stoppable){
            // From here on it is short, and it runs to its end.
            stoppable=false;
            if(page==Page.Stopping){page=Page.Progress;Render();}
            back.Visible=back.Enabled=false;
        }
        if(page!=Page.Progress||stopped!=null&&stoppable)return;
        pulse.Stop();part=total>0?(double)done/total:0;
        doing.Text=(stage=="download"?"Downloading OpenMercs ":stage=="copy"?"Copying from your files: OpenMercs ":"Checking and unpacking OpenMercs ")+version+".";
        int cut=words.IndexOf("  ·  ");
        detail.Text=(int)(part*100)+"%  ·  "+(cut<0?words:words.Substring(0,cut));
        pace.Text=cut<0?"":words.Substring(cut+5);
        body.Invalidate(new Rectangle(5,91,439,6));
    }
    void Order(string word){
        stopped=word;page=Page.Progress;Render();
        back.Enabled=false;detail.Text="Stopping…";
        try{
            var bytes=Encoding.ASCII.GetBytes(word+"\n");
            fetching.StandardInput.BaseStream.Write(bytes,0,bytes.Length);fetching.StandardInput.BaseStream.Flush();
        }catch(Exception){}
    }
    // False when the player stopped it. The page then says what is left.
    async Task<bool> Fetch(string dir,string args){
        stopped=null;stoppable=true;
        detail.Text="Checking what is already here…";
        try{return await Task.Run(()=>Follow(dir,args+" --progress --attended",p=>fetching=p,Heard));}
        finally{stoppable=false;}
    }
    async void DeleteDownload(){
        if(busy)return;
        busy=true;
        try{
            await Task.Run(()=>RunHelper(Carried(),"forget "+Quote(root)));
            Forget();
            page=Page.Stopped;Render();
        }catch(Exception e){page=Page.Failed;Render(Said(e));}
        finally{busy=false;}
    }
    static void Forget(){try{File.Delete(Begun);}catch(IOException){}catch(UnauthorizedAccessException){}}
    static string Told(string error){
        const string name="OpenMercs setup: ";
        error=error.Trim();
        return error.Length==0?"Verification helper failed.":error.StartsWith(name)?error.Substring(name.Length):error;
    }
    static string Said(Exception e){
        var system=e as System.ComponentModel.Win32Exception;
        int code=system!=null?system.NativeErrorCode:e is IOException?e.HResult&0xFFFF:0;
        return code==225||code==226?"Windows security blocked a file. Check Protection History before retrying. Keep antivirus protection on.":e.Message;
    }
    // Nothing of a package is beside this setup: it was downloaded by itself.
    static bool Alone(string dir){
        return !new DirectoryInfo(dir).EnumerateFileSystemInfos("windows-x64*").Any(f=>f.Name.EndsWith(".pack",StringComparison.OrdinalIgnoreCase)
            ||f.Name.EndsWith(".json",StringComparison.OrdinalIgnoreCase)||f.Name.EndsWith(".sig",StringComparison.OrdinalIgnoreCase));
    }
    // Whether a folder holds the whole package, by the names and sizes in its
    // own list: a glance. The helper looks closer when this says no.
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
    static bool Complete(string dir){
        var parts=Parts(dir);
        return parts.Length>0&&Plain(Path.Combine(dir,"windows-x64.sig"))
            &&parts.All(p=>Plain(Path.Combine(dir,p.Name))&&new FileInfo(Path.Combine(dir,p.Name)).Length==p.Size);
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
        foreach(var pair in new[]{new[]{InstalledName,Application.ExecutablePath},new[]{Bootstrap,Path.Combine(Carried(),Bootstrap)}}){
            var file=Path.Combine(root,pair[0]);
            // The release a download brings has a bootstrap of its own.
            if(File.Exists(file)&&(download||!Matches(file,pair[1])))File.Delete(file);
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
        // Names and sizes at a glance, and what is in them when that fails.
        if(!download&&files==null&&!Complete(package)){
            var found=Survey(package,line=>{});
            if(found==null||!found.Whole)throw new IOException(found==null?"The folder could not be looked at.":found.Words);
        }
        var installed=Path.Combine(root,InstalledName);
        // In a removed folder the old setup and bootstrap guard nothing; ClearLeftovers replaces them.
        bool left=!existing&&Leftover(root);
        if(Directory.Exists(installed)||(!left&&File.Exists(installed)&&!Matches(installed,Application.ExecutablePath)))
            throw new IOException("Another version of OpenMercs is installed here: update it from the launcher, or remove it before running this setup.");
        var helper=Path.Combine(root,Bootstrap);
        if(!left&&(existing||File.Exists(helper))&&!Matches(helper,Path.Combine(repair?Here:Carried(),Bootstrap))&&!(existing&&Vouched()))
            throw new IOException("Use the setup matching the installed bootstrap.");
        if(desk)Shortcut(Environment.SpecialFolder.DesktopDirectory,LinkAction.Check);
        if(start)Shortcut(Environment.SpecialFolder.Programs,LinkAction.Check);
    }
    // An older setup that downloaded a newer release finds that release's
    // bootstrap. It is right when the signed release installed there names it.
    bool Vouched(){
        try{RunHelper(Carried(),"vouch "+Quote(root));return true;}
        catch(IOException){return false;}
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
        using(var p=Process.Start(Start(dir,args))){
            string error=p.StandardError.ReadToEnd();p.WaitForExit();
            if(p.ExitCode!=0)throw new IOException(Told(error));
        }
    }
    static ProcessStartInfo Start(string dir,string args){
        return new ProcessStartInfo(Path.Combine(dir,Bootstrap),args){
            WorkingDirectory=dir,UseShellExecute=false,CreateNoWindow=true,RedirectStandardError=true,StandardErrorEncoding=Encoding.UTF8};
    }
    // Once the helper starts writing, let it finish its transaction. Killing it
    // between journal and slot changes would leave an ambiguous installation.
    void BeginWrite(string message){
        if(cancelled)throw new OperationCanceledException("Cancelled before making changes.");
        back.Visible=back.Enabled=false;detail.Text=message;
    }
    async void ChoosePackage(){
        using(var dialog=new FolderBrowserDialog()){
            if(dialog.ShowDialog(this)!=DialogResult.OK)return;
            package=dialog.SelectedPath;
        }
        retry=page;download=false;files=null;
        await Execute();
    }
    async void Advance(){
        if(page==Page.Stopping){page=Page.Progress;Render();return;}
        if(busy||!next.Enabled)return;
        if(page==Page.Files){
            if(next.Text==Again){Examine(package);return;}
            if(!files.Whole){
                bool take=files.Have>0;
                FromGitHub();
                own=take?package:null;
            }
            if(page!=Page.Installed)page=Page.Notice;
            Render();return;
        }
        if(page==Page.Failed){
            page=retry;
            if(page==Page.Repair||page==Page.Folder){Render();return;}
        }
        if(page==Page.Stopped)page=retry;
        if(page==Page.Folder&&download&&existing&&Registered()){page=Page.Installed;Render();return;}
        if(page<Page.Shortcuts){page++;Render();return;}
        if(page==Page.Removed||page==Page.Repaired){Close();return;}
        retry=page;
        if(page==Page.Done||page==Page.Installed){
            try{
                if(launch.Checked||page==Page.Installed)Process.Start(Path.Combine(root,Bootstrap),"start");
                Close();
            }catch(Exception e){page=Page.Failed;Render(Said(e));}
            return;
        }
        if(page==Page.Repair)download=true;
        await Execute();
    }
    bool Registered(){
        using(var key=Registry.CurrentUser.OpenSubKey(Key))
            return key!=null&&Same(key.GetValue("InstallLocation") as string,root)&&File.Exists(Path.Combine(root,InstalledName));
    }
    // The installed version once more, from GitHub or from a package.
    async Task<bool> Restore(){
        if(!download){
            BeginWrite("Verifying and restoring the signed package…");
            await Task.Run(()=>RunWithPackage(root,"repair "+Source(package),package));
            return true;
        }
        detail.Text="Asking GitHub for the latest release…";
        latest=await Task.Run(()=>Ask());
        long needed=latest.Size*2-Arrived(root,latest.Id)+67108864,free=new DriveInfo(Path.GetPathRoot(root)).AvailableFreeSpace;
        if(free<needed)throw new IOException("Not enough room on this drive. The repair needs "+Amount(needed)+", and "+Amount(free)+" is free.");
        if(cancelled)throw new OperationCanceledException("Cancelled before making changes.");
        return await Fetch(root,"repair");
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
                        if(!await Restore()){page=Page.Stopped;Render();return;}
                    }else if(existing){
                        if(cancelled)throw new OperationCanceledException("Verification cancelled.");
                        detail.Text="Checking installed files…";
                        bool restore=false;
                        try{await Task.Run(()=>RunHelper(root,"verify"));}
                        catch(IOException e){
                            if(cancelled)throw new OperationCanceledException("Verification cancelled.");
                            if(MessageBox.Show(this,e.Message+(download?"\n\nDownload this version again and repair it?":"\n\nRepair using the signed package?"),Text,MessageBoxButtons.YesNo,MessageBoxIcon.Warning,MessageBoxDefaultButton.Button2)!=DialogResult.Yes)throw;
                            restore=true;
                        }
                        if(restore&&!await Restore()){page=Page.Stopped;Render();return;}
                    }else if(download){
                        if(cancelled)throw new OperationCanceledException("Cancelled before making changes.");
                        await Task.Run(()=>{ClearLeftovers();File.WriteAllText(Begun,root);});
                        if(!await Fetch(Carried(),"fetch "+Quote(root)+(own==null?"":" --from "+Source(own)))){page=Page.Stopped;Render();return;}
                        Forget();existing=true;
                    }else{
                        BeginWrite("Verifying and installing the signed package…");
                        await Task.Run(()=>{ClearLeftovers();RunWithPackage(Carried(),"install "+Source(package)+" "+Quote(root),package);});
                        existing=true;
                    }
                    BeginWrite(removing?"Removing shortcuts…":"Finishing setup…");
                    await Task.Run(()=>Register(desk,start));
                }finally{gate.ReleaseMutex();}
            }
            page=removing?Page.Removed:repair?Page.Repaired:Page.Done;Render();
        }catch(Exception e){
            page=Page.Failed;Render(Said(e));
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
