// Windows Forms is a Windows inbox desktop framework; no browser service or upload.
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Text;
using System.Threading.Tasks;
using System.Web.Script.Serialization;
using System.Windows.Forms;
class RoiCanvas:Control{
 public Bitmap Frame;public Rectangle SelectedRegion {get;set;}Point start;bool drag;public bool Changed;
 public RoiCanvas(){DoubleBuffered=true;BackColor=Color.FromArgb(13,24,32);Cursor=Cursors.Cross;SetStyle(ControlStyles.Selectable,true);TabStop=true;AccessibleName="Review region canvas";AccessibleDescription="Arrow keys move by two source pixels. Shift plus arrows resize. Home selects the full frame.";}
 public void AdjustRegion(Keys key,bool resize){if(Frame==null)return;Rectangle r=SelectedRegion;if(r.Width<2||r.Height<2)r=new Rectangle(0,0,Frame.Width,Frame.Height);
  if(key==Keys.Home)r=new Rectangle(0,0,Frame.Width,Frame.Height);
  else {int dx=key==Keys.Left?-2:key==Keys.Right?2:0;int dy=key==Keys.Up?-2:key==Keys.Down?2:0;if(resize){r.Width=Math.Max(2,Math.Min(Frame.Width-r.X,r.Width+dx));r.Height=Math.Max(2,Math.Min(Frame.Height-r.Y,r.Height+dy));}else{r.X=Math.Max(0,Math.Min(Frame.Width-r.Width,r.X+dx));r.Y=Math.Max(0,Math.Min(Frame.Height-r.Height,r.Y+dy));}}
  SelectedRegion=r;Changed=true;Invalidate();
 }
 protected override bool IsInputKey(Keys keyData){Keys k=keyData&Keys.KeyCode;return k==Keys.Left||k==Keys.Right||k==Keys.Up||k==Keys.Down||k==Keys.Home||base.IsInputKey(keyData);}
 protected override void OnKeyDown(KeyEventArgs e){base.OnKeyDown(e);if(e.KeyCode==Keys.Left||e.KeyCode==Keys.Right||e.KeyCode==Keys.Up||e.KeyCode==Keys.Down||e.KeyCode==Keys.Home){AdjustRegion(e.KeyCode,e.Shift);e.Handled=true;e.SuppressKeyPress=true;}}
 protected override void OnGotFocus(EventArgs e){base.OnGotFocus(e);Invalidate();}
 protected override void OnLostFocus(EventArgs e){base.OnLostFocus(e);Invalidate();}

 public Rectangle DisplayRect(){if(Frame==null)return Rectangle.Empty;double f=Math.Min((double)Width/Frame.Width,(double)Height/Frame.Height);int w=(int)(Frame.Width*f),h=(int)(Frame.Height*f);return new Rectangle((Width-w)/2,(Height-h)/2,w,h);}
 public Point ToFrame(Point p){Rectangle d=DisplayRect();return new Point(Math.Max(0,Math.Min(Frame.Width,(int)Math.Round((double)(p.X-d.X)*Frame.Width/Math.Max(1,d.Width)))),Math.Max(0,Math.Min(Frame.Height,(int)Math.Round((double)(p.Y-d.Y)*Frame.Height/Math.Max(1,d.Height)))));}
 #if GUI_SMOKE
 public void TestKey(Keys k){OnKeyDown(new KeyEventArgs(k));}
 public void TestDrag(Point a,Point b){OnMouseDown(new MouseEventArgs(MouseButtons.Left,1,a.X,a.Y,0));OnMouseMove(new MouseEventArgs(MouseButtons.Left,0,b.X,b.Y,0));OnMouseUp(new MouseEventArgs(MouseButtons.Left,1,b.X,b.Y,0));}
 #endif
 public void Choose(Point a,Point b){if(Frame==null)return;Point p=ToFrame(a),q=ToFrame(b);int x=Math.Min(p.X,q.X)&~1,y=Math.Min(p.Y,q.Y)&~1,w=(Math.Max(p.X,q.X)&~1)-x,h=(Math.Max(p.Y,q.Y)&~1)-y;SelectedRegion=new Rectangle(x,y,w,h);Changed=true;Invalidate();}
 protected override void OnMouseDown(MouseEventArgs e){base.OnMouseDown(e);if(e.Button==MouseButtons.Left&&Frame!=null&&DisplayRect().Contains(e.Location)){Focus();Capture=true;start=e.Location;drag=true;}}
 protected override void OnMouseMove(MouseEventArgs e){base.OnMouseMove(e);if(drag)Choose(start,e.Location);}
 protected override void OnMouseUp(MouseEventArgs e){base.OnMouseUp(e);if(drag){Choose(start,e.Location);drag=false;Capture=false;}}
 protected override void OnPaint(PaintEventArgs e){base.OnPaint(e);if(Frame==null){TextRenderer.DrawText(e.Graphics,"Choose a clip, then Preview",Font,ClientRectangle,Color.Silver,TextFormatFlags.HorizontalCenter|TextFormatFlags.VerticalCenter);return;}Rectangle d=DisplayRect();e.Graphics.InterpolationMode=System.Drawing.Drawing2D.InterpolationMode.NearestNeighbor;e.Graphics.DrawImage(Frame,d);if(SelectedRegion.Width>0){var r=new RectangleF(d.X+SelectedRegion.X*d.Width/(float)Frame.Width,d.Y+SelectedRegion.Y*d.Height/(float)Frame.Height,SelectedRegion.Width*d.Width/(float)Frame.Width,SelectedRegion.Height*d.Height/(float)Frame.Height);using(var pen=new Pen(Color.Lime,2))e.Graphics.DrawRectangle(pen,r.X,r.Y,r.Width,r.Height);}if(Focused)ControlPaint.DrawFocusRectangle(e.Graphics,ClientRectangle,Color.White,BackColor);}
 public void LoadFrame(string p){using(var b=new Bitmap(p)){if(Frame!=null)Frame.Dispose();Frame=new Bitmap(b);}Invalidate();}
}
class Mark {public double Time;public Rectangle Region;public string Arg(){return Time.ToString("0.######",CultureInfo.InvariantCulture)+";"+Region.X+","+Region.Y+","+Region.Width+","+Region.Height;}public override string ToString(){return Time.ToString("0.###",CultureInfo.InvariantCulture)+"s  ·  "+Region.X+","+Region.Y+"  "+Region.Width+"×"+Region.Height;}}
class CaseRow {public string Path;public override string ToString(){return System.IO.Path.GetFileName(Path)+"  ·  Private candidate";}}
class Result {public int Code;public string Out,Err;}
class Window:Form{
 readonly string cli=Path.Combine(AppDomain.CurrentDomain.BaseDirectory,"bugclipcheck.exe");
 readonly JavaScriptSerializer json=new JavaScriptSerializer();
 readonly List<string> inputs=new List<string>(); readonly List<Mark> marks=new List<Mark>();
 TextBox f=new TextBox(),p=new TextBox(),outDir=new TextBox(),budget=new TextBox();
 Label status=new Label(),selected=new Label(),timeLabel=new Label(),title=new Label(),folderLabel=new Label(),byteLabel=new Label(),secondsLabel=new Label(),anchorLabel=new Label();
 Color LightInk=Color.FromArgb(25,39,46),DarkInk=Color.FromArgb(231,241,243);
 Button trust=new Button(),preview=new Button(),add=new Button(),clear=new Button(),go=new Button(),cancel=new Button(),choose=new Button(),browse=new Button(),review=new Button(),approve=new Button();
 CheckBox mute=new CheckBox(),strip=new CheckBox(),two=new CheckBox(),human=new CheckBox(),zh=new CheckBox(),dark=new CheckBox(),fastPreview=new CheckBox();
 NumericUpDown at=new NumericUpDown();TrackBar scrub=new TrackBar();ListBox anchors=new ListBox(),cases=new ListBox();
 RoiCanvas canvas=new RoiCanvas();ProgressBar progress=new ProgressBar();
 string ffhash, fphash, root, activeCancel;bool trusted,busy,updating,closing;int frameVersion;
 Process previewSession;Task<string> previewError;string sessionSource,sessionF,sessionP,sessionFHash,sessionPHash,sessionCancel;
 bool previewActive,previewCancelled,sessionInvalid,cleanupBlocked,pendingPreview;long previewGeneration;
 int sessionStarts,sessionRequests,sessionClosed;
 public Window(){
 Text="BugClipCheck · local evidence review"; MinimumSize=new Size(980,730);Size=new Size(1210,830);StartPosition=FormStartPosition.CenterScreen;Font=new Font("Segoe UI",10);AutoScaleMode=AutoScaleMode.Dpi;BackColor=Color.White; ForeColor=Color.FromArgb(25,39,46);
 root=Path.Combine(Path.GetTempPath(),"BugClipCheck-"+Guid.NewGuid().ToString("N"));Directory.CreateDirectory(root);
 var layout=new TableLayoutPanel{Dock=DockStyle.Fill,Padding=new Padding(16),ColumnCount=2,RowCount=7};layout.ColumnStyles.Add(new ColumnStyle(SizeType.Percent,65));layout.ColumnStyles.Add(new ColumnStyle(SizeType.Percent,35));for(int i=0;i<4;i++)layout.RowStyles.Add(new RowStyle(SizeType.AutoSize));layout.RowStyles.Add(new RowStyle(SizeType.Percent,100));layout.RowStyles.Add(new RowStyle(SizeType.AutoSize));layout.RowStyles.Add(new RowStyle(SizeType.AutoSize));Controls.Add(layout);
 title.Text="BUGCLIPCHECK   /   PRIVATE PREFLIGHT";title.AutoSize=true;title.Font=new Font(Font,FontStyle.Bold);title.ForeColor=Color.FromArgb(12,95,84);layout.Controls.Add(title,0,0);zh.Text="繁體中文";zh.AutoSize=true;var appearance=new FlowLayoutPanel{AutoSize=true,Dock=DockStyle.Fill,WrapContents=false};appearance.Controls.Add(zh);dark.Text="Dark";dark.AutoSize=true;appearance.Controls.Add(dark);layout.Controls.Add(appearance,1,0);zh.CheckedChanged+=(s,e)=>Language();dark.CheckedChanged+=(s,e)=>Theme();
 var helpers=new TableLayoutPanel{AutoSize=true,Dock=DockStyle.Top,ColumnCount=4,Padding=new Padding(0,3,0,3)};helpers.ColumnStyles.Add(new ColumnStyle(SizeType.AutoSize));helpers.ColumnStyles.Add(new ColumnStyle(SizeType.Percent,100));helpers.ColumnStyles.Add(new ColumnStyle(SizeType.AutoSize));helpers.ColumnStyles.Add(new ColumnStyle(SizeType.AutoSize));
 helpers.Controls.Add(new Label{Text="FFmpeg",AutoSize=true},0,0);helpers.Controls.Add(f,1,0);f.Dock=DockStyle.Fill;Button fb=new Button{Text="…",AutoSize=true};helpers.Controls.Add(fb,2,0);fb.Click+=(s,e)=>PickHelper(f);
 helpers.Controls.Add(new Label{Text="FFprobe",AutoSize=true},0,1);helpers.Controls.Add(p,1,1);p.Dock=DockStyle.Fill;Button pb=new Button{Text="…",AutoSize=true};helpers.Controls.Add(pb,2,1);pb.Click+=(s,e)=>PickHelper(p);trust.AutoSize=true;helpers.Controls.Add(trust,3,0);trust.Click+=async(s,e)=>await Trust(false);f.TextChanged+=Changed;p.TextChanged+=Changed;
 layout.Controls.Add(helpers,0,1);layout.SetColumnSpan(helpers,2);
 var files=new FlowLayoutPanel{AutoSize=true,Dock=DockStyle.Fill,WrapContents=false};choose.AutoSize=true;browse.AutoSize=true;selected.AutoSize=true;selected.MaximumSize=new Size(710,0);files.Controls.Add(choose);files.Controls.Add(selected);layout.Controls.Add(files,0,2);layout.SetColumnSpan(files,2);
 choose.Click+=(s,e)=>{using(var d=new OpenFileDialog{Filter="Video Files|*.mp4;*.mov;*.mkv;*.webm",Multiselect=true})if(d.ShowDialog()==DialogResult.OK)LoadInputs(d.FileNames);};AllowDrop=true;DragEnter+=(s,e)=>{if(e.Data.GetDataPresent(DataFormats.FileDrop)) e.Effect=DragDropEffects.Copy;};DragDrop+=(s,e)=>{if(!busy)LoadInputs((string[])e.Data.GetData(DataFormats.FileDrop));};
 var options=new FlowLayoutPanel{AutoSize=true,Dock=DockStyle.Fill,WrapContents=true};outDir.Width=330;budget.Width=110;budget.Text="10000000";folderLabel.AutoSize=true;options.Controls.Add(folderLabel);options.Controls.Add(outDir);options.Controls.Add(browse);browse.Click+=(s,e)=>{using(var d=new FolderBrowserDialog())if(d.ShowDialog()==DialogResult.OK)outDir.Text=Path.Combine(d.SelectedPath,"BugClip-"+DateTime.Now.ToString("yyyyMMdd-HHmmss"));};byteLabel.AutoSize=true;options.Controls.Add(byteLabel);options.Controls.Add(budget);mute.AutoSize=strip.AutoSize=two.AutoSize=true;options.Controls.Add(mute);options.Controls.Add(strip);options.Controls.Add(two);layout.Controls.Add(options,0,3);layout.SetColumnSpan(options,2);
 var left=new TableLayoutPanel{Dock=DockStyle.Fill,RowCount=3,ColumnCount=1};left.RowStyles.Add(new RowStyle(SizeType.AutoSize));left.RowStyles.Add(new RowStyle(SizeType.Percent,100));left.RowStyles.Add(new RowStyle(SizeType.AutoSize)); var timeline=new FlowLayoutPanel{Dock=DockStyle.Fill,AutoSize=true};at.DecimalPlaces=3;at.Increment=0.125m;at.Width=82;at.Minimum=0;at.Maximum=600;preview.AutoSize=true;timeLabel.AutoSize=true;secondsLabel.AutoSize=true;timeline.Controls.Add(secondsLabel);timeline.Controls.Add(at);timeline.Controls.Add(preview);fastPreview.AutoSize=true;fastPreview.Checked=false;timeline.Controls.Add(fastPreview);timeline.Controls.Add(timeLabel);fastPreview.CheckedChanged+=(s,e)=>InvalidatePreview(true);left.Controls.Add(timeline,0,0);canvas.Dock=DockStyle.Fill;left.Controls.Add(canvas,0,1);scrub.Dock=DockStyle.Fill;scrub.Minimum=0;scrub.Maximum=1000;scrub.TickStyle=TickStyle.None;left.Controls.Add(scrub,0,2);scrub.ValueChanged+=(s,e)=>{if(!updating){InvalidatePreview(false);updating=true;at.Value=Math.Min(at.Maximum,Math.Round((decimal)scrub.Value/scrub.Maximum*at.Maximum,3));updating=false;}};
 scrub.MouseUp+=async(s,e)=>{if(previewActive)pendingPreview=true;else if(!busy)await PreviewFrame();};at.ValueChanged+=(s,e)=>{if(!updating){InvalidatePreview(false);updating=true;scrub.Value=(int)(at.Value/Math.Max(at.Maximum,1m)*scrub.Maximum);updating=false;}};preview.Click+=async(s,e)=>await PreviewFrame();
 layout.Controls.Add(left,0,4);
 var right=new TableLayoutPanel{Dock=DockStyle.Fill,RowCount=6,ColumnCount=1};right.RowStyles.Add(new RowStyle(SizeType.AutoSize));right.RowStyles.Add(new RowStyle(SizeType.Percent,45));right.RowStyles.Add(new RowStyle(SizeType.AutoSize));right.RowStyles.Add(new RowStyle(SizeType.Percent,55));right.RowStyles.Add(new RowStyle(SizeType.AutoSize));right.RowStyles.Add(new RowStyle(SizeType.AutoSize));
 anchorLabel.AutoSize=true;anchorLabel.MaximumSize=new Size(340,0);right.Controls.Add(anchorLabel,0,0);anchors.Dock=DockStyle.Fill;right.Controls.Add(anchors,0,1);var ab=new FlowLayoutPanel{Dock=DockStyle.Fill,AutoSize=true};add.AutoSize=clear.AutoSize=true;ab.Controls.Add(add);ab.Controls.Add(clear);right.Controls.Add(ab,0,2);add.Click+=(s,e)=>AddMark();clear.Click+=(s,e)=>{marks.Clear();anchors.Items.Clear();};cases.Dock=DockStyle.Fill;right.Controls.Add(cases,0,3);cases.SelectedIndexChanged+=(s,e)=>{human.Checked=false;EnableActions();};human.AutoSize=true;human.AutoSize=false;human.Width=340;human.Height=52;right.Controls.Add(human,0,4);var rb=new FlowLayoutPanel{Dock=DockStyle.Fill,AutoSize=true};review.AutoSize=approve.AutoSize=true;rb.Controls.Add(review);rb.Controls.Add(approve);right.Controls.Add(rb,0,5);review.Click+=(s,e)=>{if(cases.SelectedItem!=null)Process.Start(Path.Combine(((CaseRow)cases.SelectedItem).Path,"review.html"));};human.CheckedChanged+=(s,e)=>EnableActions();approve.Click+=async(s,e)=>await Approve(false);
 layout.Controls.Add(right,1,4);
 var bar=new FlowLayoutPanel{AutoSize=true,Dock=DockStyle.Fill};go.AutoSize=cancel.AutoSize=true;progress.Width=160;bar.Controls.Add(go);bar.Controls.Add(cancel);bar.Controls.Add(progress);layout.Controls.Add(bar,0,5);layout.SetColumnSpan(bar,2);go.Click+=async(s,e)=>await Prepare();cancel.Click+=(s,e)=>RequestCancel();
 status.AutoSize=true;status.MaximumSize=new Size(1130,0);layout.Controls.Add(status,0,6);layout.SetColumnSpan(status,2);
 FormClosing+=(s,e)=>{if(busy){RequestCancel();e.Cancel=true;closing=true;}else if(!ClosePreviewSession()||!CleanOldPreviewFiles()){e.Cancel=true;status.Text="Preview worker or files did not close; retry closing.";}};FormClosed+=(s,e)=>Cleanup();Disposed+=(s,e)=>Cleanup();
 Language();Theme();EnableActions();
 }
 string L(string en,string ch){return zh.Checked?ch:en;}
 void Language(){title.Text=L("BUGCLIPCHECK   /   PRIVATE PREFLIGHT","BUGCLIPCHECK  ／ 私人影片驗收");folderLabel.Text=L("New private folder","新私人目錄");byteLabel.Text=L("Max bytes","容量上限 (bytes)");secondsLabel.Text=L("Seconds","秒數");anchorLabel.Text=L("Anchors · drag or focus canvas; ↑↓←→ move, Shift resize","重點 · 拖選或聚焦畫面；方向鍵移動、Shift 調整");dark.Text=L("Dark","深色");canvas.AccessibleName=L("Review region canvas","驗收框選畫面");canvas.AccessibleDescription=L("Arrow keys move by two source pixels. Shift plus arrows resize. Home selects full frame.","方向鍵移動兩個像素，Shift 加方向鍵調整大小，Home 選全畫面。");f.AccessibleName="FFmpeg executable";p.AccessibleName="FFprobe executable";outDir.AccessibleName=folderLabel.Text;budget.AccessibleName=byteLabel.Text;at.AccessibleName=secondsLabel.Text;scrub.AccessibleName=L("Timeline","時間軸");anchors.AccessibleName=L("Anchor list","重點清單");cases.AccessibleName=L("Private candidate list","私人候選清單");trust.Text=L("Verify helpers","驗證工具");choose.Text=L("Choose / drop clips","選取／拖放影片");browse.Text=L("Choose parent…","選取上層…");fastPreview.Text=L("Fast preview (experimental)","快速預覽（實驗）");fastPreview.AccessibleName=fastPreview.Text;fastPreview.AccessibleDescription=L("Opt-in local timeline session. Every preview revalidates source and helper fingerprints.","選用本機時間軸工作階段，每次預覽均重新核對來源及工具指紋。");preview.Text=L("Preview","預覽");add.Text=L("Add anchor","加入重點");clear.Text=L("Clear anchors","清除重點");go.Text=L("Prepare private copies","建立私人候選");cancel.Text=L("Cancel","取消");review.Text=L("Open review","開啟驗收");approve.Text=L("Export share copy","輸出分享副本");human.Text=L("I reviewed every anchor and the entire clip (including privacy).","已逐個重點比較、播放完整影片及核對私隱。");mute.Text=L("Mute","靜音");strip.Text=L("Strip ordinary tags","移除一般標籤");two.Text=L("Two-pass CPU","兩次編碼");if(!busy)status.Text=L("Choose known trusted FFmpeg programs. Nothing is uploaded.","請選取信任的 FFmpeg 工具。不會上傳。");}
 void Theme(){Color bg=dark.Checked?Color.FromArgb(17,27,34):Color.White;Color panel=dark.Checked?Color.FromArgb(32,47,55):Color.White;Color ink=dark.Checked?DarkInk:LightInk;ApplyTheme(this,bg,panel,ink);title.ForeColor=dark.Checked?Color.FromArgb(116,220,195):Color.FromArgb(12,95,84);canvas.BackColor=Color.FromArgb(13,24,32);Invalidate(true);}
 void ApplyTheme(Control c,Color bg,Color panel,Color ink){if(c is RoiCanvas)return;c.ForeColor=ink;c.BackColor=(c is TextBox||c is ListBox||c is NumericUpDown||c is Button)?panel:bg;if(c is Button){var b=(Button)c;b.UseVisualStyleBackColor=false;b.FlatStyle=FlatStyle.Flat;b.FlatAppearance.BorderColor=dark.Checked?Color.FromArgb(83,107,115):Color.FromArgb(180,194,198);}foreach(Control ch in c.Controls)ApplyTheme(ch,bg,panel,ink);}
 void Changed(object s,EventArgs e){trusted=false;InvalidatePreview(true);EnableActions();}
 void SetBusy(bool b){busy=b;progress.Style=b?ProgressBarStyle.Marquee:ProgressBarStyle.Blocks;EnableActions();if(!b&&closing)BeginInvoke((Action)(()=>Close()));}
 void EnableActions(){bool ready=!busy&&!cleanupBlocked;f.Enabled=p.Enabled=trust.Enabled=choose.Enabled=outDir.Enabled=budget.Enabled=preview.Enabled=add.Enabled=clear.Enabled=ready;fastPreview.Enabled=!busy;preview.Enabled=ready&&trusted&&inputs.Count>0;add.Enabled=ready&&hasFrame;go.Enabled=ready&&trusted&&inputs.Count>0&&marks.Count>0;cancel.Enabled=busy&&activeCancel!=null;review.Enabled=ready&&cases.SelectedIndex>=0;approve.Enabled=review.Enabled&&human.Checked;mute.Enabled=strip.Enabled=two.Enabled=ready;at.Enabled=scrub.Enabled=!busy||previewActive;}
 void PickHelper(TextBox t){using(var d=new OpenFileDialog{Filter="Executable|*.exe"})if(d.ShowDialog()==DialogResult.OK)t.Text=d.FileName;}
 void LoadInputs(string[] files){InvalidatePreview(true);updating=true;at.Maximum=600;at.Value=0;scrub.Value=0;updating=false;inputs.Clear();inputs.AddRange(files.Distinct(StringComparer.OrdinalIgnoreCase).Take(32));selected.Text=inputs.Count+" clip(s): "+(inputs.Count==0?"":Path.GetFileName(inputs[0]));if(inputs.Count>1)selected.Text+=" · same anchors for every clip";marks.Clear();anchors.Items.Clear();cases.Items.Clear();if(canvas.Frame!=null){canvas.Frame.Dispose();canvas.Frame=null;}canvas.SelectedRegion=Rectangle.Empty;canvas.Invalidate();EnableActions();}
 static string Quote(string s){var b=new StringBuilder("\"");int slash=0;foreach(char c in s){if(c=='\\'){slash++;continue;}if(c=='"'){b.Append('\\',slash*2+1);b.Append('"');}else{b.Append('\\',slash);b.Append(c);}slash=0;}b.Append('\\',slash*2);return b.Append('"').ToString();}
 async Task<Result> Run(params string[] args){return await Task.Run(()=>{var si=new ProcessStartInfo(cli,String.Join(" ",args.Select(Quote))){UseShellExecute=false,CreateNoWindow=true,RedirectStandardError=true,RedirectStandardOutput=true,WorkingDirectory=root};using(var process=Process.Start(si)){var o=process.StandardOutput.ReadToEndAsync();var e=process.StandardError.ReadToEndAsync();process.WaitForExit();Task.WaitAll(o,e);return new Result{Code=process.ExitCode,Out=o.Result,Err=e.Result};}});}
 Dictionary<string,object> Parse(Result r){if(r.Code!=0)throw new InvalidOperationException(r.Err.Length>0?r.Err:r.Out);return json.Deserialize<Dictionary<string,object>>(r.Out);}
 async Task<bool> Trust(bool automated){InvalidatePreview(true);if(!ClosePreviewSession())return false;SetBusy(true);try{if(!automated&&MessageBox.Show(L("Only select executables from a trusted supplier. Verification executes both selected files and fingerprints them. Continue?","只應選取可信來源執行檔。驗證會執行這兩個檔案及計算指紋。繼續？"),Text,MessageBoxButtons.YesNo)!=DialogResult.Yes)return false;var r=Parse(await Run("doctor","--ffmpeg",f.Text,"--ffprobe",p.Text));trusted=Convert.ToBoolean(r["supported"]);ffhash=(string)r["ffmpeg_sha256"];fphash=(string)r["ffprobe_sha256"];status.Text=Convert.ToString(r["ffmpeg"])+" · "+Convert.ToString(r["ffprobe"])+" · SHA-256 "+ffhash.Substring(0,12)+"…";return trusted;}catch(Exception e){trusted=false;status.Text=e.Message;return false;}finally{SetBusy(false);}}

 void ClearDisplayed(){hasFrame=false;if(canvas.Frame!=null){canvas.Frame.Dispose();canvas.Frame=null;}canvas.SelectedRegion=Rectangle.Empty;canvas.Changed=false;canvas.Invalidate();timeLabel.Text="";}
 void InvalidatePreview(bool closeWorker){
  previewGeneration++;ClearDisplayed();
  if(closeWorker){pendingPreview=false;sessionInvalid=true;if(previewActive){RequestCancel();}else ClosePreviewSession();}
  EnableActions();
 }
 void Cleanup(){if(previewActive)return;if(!ClosePreviewSession())return;ClearDisplayed();try{if(Directory.Exists(root)){foreach(var item in Directory.GetFiles(root))File.Delete(item);Directory.Delete(root);}}catch(IOException){}catch(UnauthorizedAccessException){}}
 static void RemoveOwned(string file){if(file!=null)try{File.Delete(file);}catch(IOException){}catch(UnauthorizedAccessException){}}
 bool CleanOldPreviewFiles(){
  try{foreach(string pattern in new[]{"frame-*.png","preview-cancel-*","preview-session-cancel-*"}){
   foreach(string owned in Directory.GetFiles(root,pattern)){if(String.Equals(owned,sessionCancel,StringComparison.OrdinalIgnoreCase))continue;File.Delete(owned);}
  }return true;}catch(IOException){return false;}catch(UnauthorizedAccessException){return false;}
 }
 static async Task<string> BoundedStderr(StreamReader reader){char[] buf=new char[256];var b=new StringBuilder();int n;while((n=await reader.ReadAsync(buf,0,buf.Length).ConfigureAwait(false))>0){int take=Math.Min(n,4096-b.Length);if(take>0)b.Append(buf,0,take);}return b.ToString();}
 static async Task<string> BoundedLine(StreamReader reader){char[] one=new char[1];var b=new StringBuilder();while(true){int n=await reader.ReadAsync(one,0,1);if(n==0){if(b.Length!=0)throw new InvalidOperationException("Incomplete preview response.");return null;}if(one[0]=='\n')return b.ToString().TrimEnd('\r');if(b.Length>=4096)throw new InvalidOperationException("Preview response exceeds limit.");b.Append(one[0]);}}
 bool ClosePreviewSession(){
  var worker=previewSession;if(worker==null){cleanupBlocked=false;sessionInvalid=false;return true;}
  if(previewActive){sessionInvalid=true;return false;}
  try{if(!worker.HasExited){try{worker.StandardInput.Close();}catch(IOException){}catch(InvalidOperationException){}
   if(!worker.WaitForExit(500)){if(sessionCancel!=null&&!File.Exists(sessionCancel))File.WriteAllText(sessionCancel,"cancel");if(!worker.WaitForExit(1000)){worker.Kill();worker.WaitForExit(500);}}
  }if(!worker.HasExited){cleanupBlocked=true;return false;}}
  catch(Exception){try{if(!worker.HasExited){cleanupBlocked=true;return false;}}catch(Exception){cleanupBlocked=true;return false;}}
  previewSession=null;previewError=null;sessionSource=sessionF=sessionP=sessionFHash=sessionPHash=null;RemoveOwned(sessionCancel);sessionCancel=null;sessionClosed++;sessionInvalid=cleanupBlocked=false;worker.Dispose();return true;
 }
 async Task<Dictionary<string,object>> SessionFrame(string source,decimal requested,string image){
  if(cleanupBlocked||sessionInvalid)throw new InvalidOperationException("Preview session unavailable. Restart preview or turn off Fast preview.");
  if(previewSession==null){
   sessionCancel=Path.Combine(root,"preview-session-cancel-"+Guid.NewGuid().ToString("N"));
   string[] args={"frame-session","--ffmpeg",f.Text,"--ffprobe",p.Text,"--ffmpeg-sha256",ffhash,"--ffprobe-sha256",fphash,"--input",source,"--cancel-file",sessionCancel};
   var si=new ProcessStartInfo(cli,String.Join(" ",args.Select(Quote))){UseShellExecute=false,CreateNoWindow=true,RedirectStandardInput=true,RedirectStandardOutput=true,RedirectStandardError=true,StandardOutputEncoding=Encoding.UTF8,StandardErrorEncoding=Encoding.UTF8,WorkingDirectory=root};
   var worker=new Process{StartInfo=si};try{worker.Start();}catch{worker.Dispose();RemoveOwned(sessionCancel);sessionCancel=null;throw;}
   previewSession=worker;previewError=BoundedStderr(worker.StandardError);sessionSource=source;sessionF=f.Text;sessionP=p.Text;sessionFHash=ffhash;sessionPHash=fphash;sessionStarts++;
  }
  var proc=previewSession;if(proc.HasExited||sessionSource!=source||sessionF!=f.Text||sessionP!=p.Text||sessionFHash!=ffhash||sessionPHash!=fphash)throw new InvalidOperationException("Preview session identity changed. Begin a new preview.");
  activeCancel=sessionCancel;EnableActions();
  var bytes=new UTF8Encoding(false).GetBytes(json.Serialize(new object[]{requested,image})+"\n");if(bytes.Length>32768)throw new InvalidOperationException("Preview request exceeds limit.");
  sessionRequests++;await proc.StandardInput.BaseStream.WriteAsync(bytes,0,bytes.Length);await proc.StandardInput.BaseStream.FlushAsync();
  string reply=await BoundedLine(proc.StandardOutput);
  if(reply==null){if(!proc.HasExited)await Task.Run(()=>proc.WaitForExit(500));string error="";if(previewError!=null&&await Task.WhenAny(previewError,Task.Delay(500))==previewError)error=await previewError;throw new InvalidOperationException(error.Length>0?error:"Fast preview worker did not complete. Restart preview or turn off Fast preview.");}
  return json.Deserialize<Dictionary<string,object>>(reply);
 }


#if GUI_SMOKE
 string testImage;Dictionary<string,object> testMetadata;double testWorkerMs,testCanvasMs;
 TaskCompletionSource<bool> testPreviewDone;Func<Task> testAfterDecode;
 static string HashBytes(byte[] data){using(var h=System.Security.Cryptography.SHA256.Create())return BitConverter.ToString(h.ComputeHash(data)).Replace("-","").ToLowerInvariant();}
 static string HashFile(string path){using(var h=System.Security.Cryptography.SHA256.Create())using(var stream=File.OpenRead(path))return BitConverter.ToString(h.ComputeHash(stream)).Replace("-","").ToLowerInvariant();}
 string CanvasRgb(){var b=canvas.Frame;if(b==null)throw new Exception("no displayed frame");
  var d=b.LockBits(new Rectangle(0,0,b.Width,b.Height),System.Drawing.Imaging.ImageLockMode.ReadOnly,System.Drawing.Imaging.PixelFormat.Format24bppRgb);
  try{using(var h=System.Security.Cryptography.SHA256.Create()){byte[] row=new byte[b.Width*3];byte[] rgb=new byte[row.Length];
   for(int y=0;y<b.Height;y++){System.Runtime.InteropServices.Marshal.Copy(IntPtr.Add(d.Scan0,y*d.Stride),row,0,row.Length);for(int x=0;x<row.Length;x+=3){rgb[x]=row[x+2];rgb[x+1]=row[x+1];rgb[x+2]=row[x];}h.TransformBlock(rgb,0,rgb.Length,rgb,0);}
   h.TransformFinalBlock(new byte[0],0,0);return BitConverter.ToString(h.Hash).Replace("-","").ToLowerInvariant();}
  }finally{b.UnlockBits(d);}
 }
 Task<bool> ClickPreview(){testPreviewDone=new TaskCompletionSource<bool>();var task=testPreviewDone.Task;typeof(Button).GetMethod("OnClick",System.Reflection.BindingFlags.Instance|System.Reflection.BindingFlags.NonPublic).Invoke(preview,new object[]{EventArgs.Empty});return task;}

 void Demand(bool ok,string label,List<string> checks){if(!ok)throw new Exception(label+": "+status.Text);checks.Add(label);}
 string TakeProof(){string h=HashFile(testImage);RemoveOwned(testImage);testImage=null;return h;}
 public async Task SessionSmoke(string specPath,string output){
  var spec=json.Deserialize<Dictionary<string,object>>(File.ReadAllText(specPath,Encoding.UTF8));
  string ff=(string)spec["ff"],fp=(string)spec["fp"],shortClip=(string)spec["clip"],second=(string)spec["second"],demo=(string)spec["demo"],folder=(string)spec["folder"];
  var checks=new List<string>();Action<bool,string> demand=(ok,label)=>Demand(ok,label,checks);
  demand(!fastPreview.Checked&&fastPreview.TabStop,"opt-in unchecked and accessible");
  f.Text=ff;p.Text=fp;LoadInputs(new[]{shortClip});demand(await Trust(true),"trusted helper fingerprints");
  demand(await ClickPreview(),"normal GUI preview");string normal=TakeProof(),normalRGB=CanvasRgb();var normalMeta=json.Serialize(testMetadata);
  fastPreview.Checked=true;demand(await ClickPreview(),"new accelerated preview");
  demand(TakeProof()==normal&&CanvasRgb()==normalRGB&&json.Serialize(testMetadata)==normalMeta,"stable GUI exact PNG/bitmap/metadata");
  int pid=previewSession.Id;at.Value=1.0m;demand(await ClickPreview(),"new anchor on same worker");string next=TakeProof();
  demand(previewSession.Id==pid&&hasFrame,"same process session reused");at.Value=0;demand(await ClickPreview()&&TakeProof()==normal,"revisit exact PNG");
  // Actual seek event while old worker output is deliberately held before publication.
  testAfterDecode=()=>{at.Value=2.0m;return Task.FromResult(0);};
  at.Value=1.0m;demand(!await ClickPreview()&&!hasFrame&&canvas.Frame==null&&!add.Enabled,"delayed old seek cannot restore old crop");
  demand(await ClickPreview()&&hasFrame&&shownTime>=2.0,"current seek publishes current frame");TakeProof();
  testAfterDecode=()=>{LoadInputs(new[]{second});return Task.FromResult(0);};
  at.Value=1.0m;demand(!await ClickPreview()&&!hasFrame&&canvas.Frame==null&&!add.Enabled&&previewSession==null,"delayed previous source rejected and worker terminated");
  demand(await ClickPreview()&&inputs[0]==second&&hasFrame,"new source current frame");TakeProof();
  testAfterDecode=()=>{at.Value=0.5m;at.Value=1.0m;scrub.Value=600;return Task.FromResult(0);};
  at.Value=0;demand(!await ClickPreview()&&!hasFrame&&canvas.Frame==null,"rapid actual seek events reject stale result");
  decimal last=at.Value;demand(await ClickPreview()&&shownTime+0.000001>=Convert.ToDouble(last),"latest rapid seek frame");TakeProof();
  // Dispatch the real MouseUp handler while a completed old frame waits; only newest seek is queued.
  testAfterDecode=()=>{scrub.Value=300;typeof(Control).GetMethod("OnMouseUp",System.Reflection.BindingFlags.Instance|System.Reflection.BindingFlags.NonPublic).Invoke(scrub,new object[]{new MouseEventArgs(MouseButtons.Left,1,1,1,0)});return Task.FromResult(0);};
  at.Value=0;demand(!await ClickPreview(),"mouse-up queued seek discards completed old result");
  var wait=Stopwatch.StartNew();while((busy||!hasFrame)&&wait.ElapsedMilliseconds<10000)await Task.Delay(20);
  demand(hasFrame&&add.Enabled&&shownTime+0.000001>=Convert.ToDouble(at.Value),"queued scrub mouse-up publishes only newest frame");TakeProof();
  // The scrub path must invalidate an existing crop, even though it suppresses at.ValueChanged.
  scrub.Value=200;demand(!hasFrame&&!add.Enabled&&canvas.Frame==null,"scrub immediately invalidates crop");
  demand(await ClickPreview(),"scrub current preview");TakeProof();
  var pending=ClickPreview();RequestCancel();demand(!await pending&&previewSession==null&&!hasFrame&&canvas.Frame==null,"active cancel aborts and clears");
  demand(await ClickPreview(),"fresh session after cancellation");TakeProof();previewSession.Kill();previewSession.WaitForExit();
  demand(!await ClickPreview()&&previewSession==null&&!hasFrame,"worker failure fail closed");
  fastPreview.Checked=false;demand(await ClickPreview()&&previewSession==null,"explicit standard fallback");TakeProof();
  fastPreview.Checked=true;
  // Mutate only an owned copy; restore mtime and preserve length.
  string mutable=Path.Combine(folder,"mutable.mp4");File.Copy(shortClip,mutable);
  LoadInputs(new[]{mutable});demand(await ClickPreview(),"first immutable copy");TakeProof();
  var oldTime=File.GetLastWriteTimeUtc(mutable);long length=new FileInfo(mutable).Length;
  using(var m=File.Open(mutable,FileMode.Open,FileAccess.ReadWrite,FileShare.None)){m.Seek(-1,SeekOrigin.End);int b=m.ReadByte();m.Seek(-1,SeekOrigin.End);m.WriteByte((byte)(b^1));}
  File.SetLastWriteTimeUtc(mutable,oldTime);demand(new FileInfo(mutable).Length==length&&File.GetLastWriteTimeUtc(mutable)==oldTime,"same-size restored mtime fixture");
  demand(!await ClickPreview()&&previewSession==null&&!hasFrame&&!add.Enabled&&status.Text.Contains("source changed"),"restored mtime source change rejected");
  string replace=Path.Combine(folder,"replace.mp4");File.Copy(shortClip,replace);LoadInputs(new[]{replace});demand(await ClickPreview(),"identical replacement first");TakeProof();
  oldTime=File.GetLastWriteTimeUtc(replace);File.Move(replace,Path.Combine(folder,"previous.mp4"));File.Copy(shortClip,replace);File.SetLastWriteTimeUtc(replace,oldTime);
  demand(!await ClickPreview()&&previewSession==null&&!hasFrame&&status.Text.Contains("source changed"),"identical content new file identity rejected");
  // Change a copy of the selected helper only, never the installed originals.
  string helperCopy=Path.Combine(folder,"ffmpeg-copy.exe");File.Copy(ff,helperCopy);f.Text=helperCopy;demand(!trusted,"helper selection invalidates trust");
  LoadInputs(new[]{shortClip});demand(await Trust(true)&&await ClickPreview(),"trusted helper copy first");TakeProof();
  // Windows image/AV handles may linger briefly after helper exit; bounded wait on our own synthetic copy.
  bool helperMutated=false;for(int attempt=0;attempt<20&&!helperMutated;attempt++){
   try{using(var m=File.Open(helperCopy,FileMode.Open,FileAccess.ReadWrite,FileShare.None)){m.Seek(-1,SeekOrigin.End);int b=m.ReadByte();m.Seek(-1,SeekOrigin.End);m.WriteByte((byte)(b^1));}helperMutated=true;}
   catch(IOException){} if(!helperMutated)await Task.Delay(100);
  }
  demand(helperMutated,"synthetic helper copy editable after bounded idle wait");
  demand(!await ClickPreview()&&previewSession==null&&!hasFrame&&!trusted&&status.Text.Contains("helper fingerprint changed"),"helper mutation rejected before execution");
  f.Text=ff;demand(await Trust(true),"explicit helper retrust");
  // Original generated faux UI and precise crop. Prepare closes idle preview worker.
  LoadInputs(new[]{demo});outDir.Text=Path.Combine(folder,"private");budget.Text="50000";string beforeDemo=HashFile(demo);
  demand(await ClickPreview(),"demo preview");TakeProof();
  canvas.SelectedRegion=new Rectangle(16,28,178,34);var original=canvas.SelectedRegion;canvas.TestKey(Keys.Right);canvas.TestKey(Keys.Left);canvas.TestKey(Keys.Shift|Keys.Right);canvas.TestKey(Keys.Shift|Keys.Left);
  demand(canvas.SelectedRegion==original,"actual ROI keyboard source-pixel parity");
  AddMark();demand(marks.Count==1&&go.Enabled,"add verified current anchor");
  demand(await Prepare()&&cases.Items.Count==1&&previewSession==null,"private preflight closes preview worker");
  string casePath=((CaseRow)cases.SelectedItem).Path;var rep=json.Deserialize<Dictionary<string,object>>(File.ReadAllText(Path.Combine(casePath,"report.json")));
  demand((string)rep["technical_checks"]=="passed"&&new FileInfo(Path.Combine(casePath,"clip.mp4")).Length<=50000&&HashFile(demo)==beforeDemo,"byte cap source hash and preflight parity");
  demand(!approve.Enabled&&!await Approve(true),"human approval must be explicit");
  human.Checked=true;demand(await Approve(true),"explicit synthetic export");
  string share=Directory.GetDirectories(folder,"BugClip-share-*").Single();var receipt=json.Deserialize<Dictionary<string,object>>(File.ReadAllText(Path.Combine(share,"receipt.json")));
  demand(Directory.GetFiles(share).Length==2&&new FileInfo(Path.Combine(share,"clip.mp4")).Length<=50000&&(string)receipt["human_review"]=="user_confirmed"&&HashFile(demo)==beforeDemo,"export contents byte cap and source unchanged");
  // Active close uses real FormClosing handler. Reset only test close scheduling so evidence can be recorded before closing.
  LoadInputs(new[]{shortClip});var active=ClickPreview();var during=new FormClosingEventArgs(CloseReason.UserClosing,false);OnFormClosing(during);closing=false;
  demand(during.Cancel&&!await active&&previewSession==null&&!hasFrame,"active form close cancels and waits");
  string locked=Path.Combine(root,"frame-locked.png");
  using(var hold=new FileStream(locked,FileMode.CreateNew,FileAccess.ReadWrite,FileShare.None)){
   hold.WriteByte(1);hold.Flush();demand(!await ClickPreview()&&!hasFrame&&Directory.GetFiles(root,"frame-*.png").Length==1,"locked temporary preview refuses additional images");
  }
    demand(await ClickPreview(),"idle worker before close");TakeProof();var idle=new FormClosingEventArgs(CloseReason.UserClosing,false);OnFormClosing(idle);
  demand(!idle.Cancel&&previewSession==null&&!cleanupBlocked,"idle close exits worker");
  demand(sessionStarts==sessionClosed,"all own preview workers exited");
  demand(Directory.GetFiles(root,"frame-*.png").Length==0,"no retained preview images");
  demand(HashFile(ff)==(string)spec["ffhash"]&&HashFile(fp)==(string)spec["fphash"],"installed helpers unchanged");
  File.WriteAllText(output,json.Serialize(new{passed=checks.Count,checks=checks,sessionStarts=sessionStarts,sessionClosed=sessionClosed,sessionRequests=sessionRequests,root=root}),new UTF8Encoding(false));
 }
 public async Task Bench(string specPath,string output){
  var spec=json.Deserialize<Dictionary<string,object>>(File.ReadAllText(specPath,Encoding.UTF8));
  f.Text=(string)spec["ff"];p.Text=(string)spec["fp"];LoadInputs(new[]{(string)spec["clip"]});fastPreview.Checked=true;
  if(!await Trust(true))throw new Exception("trust failed "+status.Text);
  if(ffhash!=(string)spec["ffhash"]||fphash!=(string)spec["fphash"])throw new Exception("trusted helper fingerprint mismatch");
  var ts=((System.Collections.IEnumerable)spec["anchors"]).Cast<object>().Select(x=>Convert.ToDecimal(x,CultureInfo.InvariantCulture)).ToArray();
  var data=new List<object>();
  foreach(var t in ts){
   at.Value=t;var sw=Stopwatch.StartNew();bool ok=await ClickPreview();sw.Stop();
   if(!ok||!hasFrame||testMetadata==null||canvas.Frame==null||!add.Enabled)throw new Exception("preview failed "+status.Text);
   var png=HashFile(testImage);var rgb=CanvasRgb();File.Delete(testImage);
   if(canvas.SelectedRegion!=new Rectangle(0,0,canvas.Frame.Width,canvas.Frame.Height))throw new Exception("selection mismatch");
   data.Add(new{at=t,ms=sw.Elapsed.TotalMilliseconds,workerMs=testWorkerMs,canvasMs=testCanvasMs,metadata=testMetadata,png=png,rgb=rgb});
  }
  if(!ClosePreviewSession()||sessionStarts!=sessionClosed)throw new Exception("worker cleanup");var statusInfo=new{ffhash=ffhash,fphash=fphash,pages=data,root=root,sessionStarts=sessionStarts,sessionClosed=sessionClosed,sessionRequests=sessionRequests};
  File.WriteAllText(output,json.Serialize(statusInfo),new UTF8Encoding(false));
 }
#endif

 double shownTime;bool hasFrame;

 async Task<bool> PreviewFrame(){
  if(busy||cleanupBlocked||closing||inputs.Count==0||!trusted)return false;
  if(!CleanOldPreviewFiles()){ClearDisplayed();EnableActions();status.Text="Preview temporary files are locked; retry after they are released.";
#if GUI_SMOKE
   if(testPreviewDone!=null){var blocked=testPreviewDone;testPreviewDone=null;blocked.TrySetResult(false);}
#endif
   return false;}
  string source=inputs[0],ff=f.Text,fp=p.Text,fh=ffhash,ph=fphash;decimal requested=at.Value;long generation=++previewGeneration;bool useSession=fastPreview.Checked;bool success=false;
  previewCancelled=false;previewActive=true;pendingPreview=false;ClearDisplayed();SetBusy(true);status.Text=L("Decoding preview…","解碼預覽…");
  string file=Path.Combine(root,"frame-"+(++frameVersion)+".png");
  try{
#if GUI_SMOKE
   var workerClock=Stopwatch.StartNew();testMetadata=null;testImage=null;
#endif
   Dictionary<string,object> r;
   if(useSession){r=await SessionFrame(source,requested,file);}
   else{activeCancel=Path.Combine(root,"preview-cancel-"+Guid.NewGuid().ToString("N"));EnableActions();r=Parse(await Run("frame","--ffmpeg",ff,"--ffprobe",fp,"--ffmpeg-sha256",fh,"--ffprobe-sha256",ph,"--cancel-file",activeCancel,"--input",source,"--at",requested.ToString(CultureInfo.InvariantCulture),"--image",file));}
#if GUI_SMOKE
   workerClock.Stop();testWorkerMs=workerClock.Elapsed.TotalMilliseconds;
   if(testAfterDecode!=null){var hook=testAfterDecode;testAfterDecode=null;await hook();}
   var canvasClock=Stopwatch.StartNew();
#endif
   if(previewCancelled||closing||generation!=previewGeneration||inputs.Count==0||inputs[0]!=source||at.Value!=requested||f.Text!=ff||p.Text!=fp||ffhash!=fh||fphash!=ph||fastPreview.Checked!=useSession||!trusted){status.Text=L("Preview superseded; request the current frame.","預覽已作廢，請預覽目前影格。");return false;}
   canvas.LoadFrame(file);canvas.SelectedRegion=new Rectangle(0,0,canvas.Frame.Width,canvas.Frame.Height);canvas.Invalidate();
   if(Convert.ToInt32(r["width"])!=canvas.Frame.Width||Convert.ToInt32(r["height"])!=canvas.Frame.Height)throw new InvalidOperationException("Preview dimensions mismatch.");
   shownTime=Convert.ToDouble(r["timestamp"],CultureInfo.InvariantCulture);hasFrame=true;updating=true;at.Maximum=Math.Max(0.001m,Math.Round((decimal)Convert.ToDouble(r["duration"])-0.001m,3));scrub.Value=Math.Min(scrub.Maximum,(int)(at.Value/Math.Max(at.Maximum,1m)*scrub.Maximum));updating=false;
   timeLabel.Text=shownTime.ToString("0.###",CultureInfo.InvariantCulture)+" s · frame "+r["frame"]+" · "+canvas.Frame.Width+"×"+canvas.Frame.Height;
   status.Text=L("Drag a rectangle over the important detail, then Add anchor.","拖曳框選重點，再加入錨點。");
#if GUI_SMOKE
   canvasClock.Stop();testCanvasMs=canvasClock.Elapsed.TotalMilliseconds;testMetadata=r;testImage=file;
#endif
   success=true;return true;
  }catch(Exception e){ClearDisplayed();if(useSession){sessionInvalid=true;if(!previewCancelled&&generation==previewGeneration){marks.Clear();anchors.Items.Clear();cases.Items.Clear();human.Checked=false;if(e.Message.Contains("helper fingerprint changed"))trusted=false;}}status.Text=previewCancelled?L("Preview cancelled.","已取消預覽。"):e.Message;return false;}
  finally{
   string cancelPath=activeCancel;activeCancel=null;previewActive=false;
   if(!success)ClearDisplayed();
   if(useSession&&(sessionInvalid||previewCancelled||closing))ClosePreviewSession();
   if(!useSession)RemoveOwned(cancelPath);
#if GUI_SMOKE
   if(!success||testImage!=file)RemoveOwned(file);
#else
   RemoveOwned(file);
#endif
   SetBusy(false);
   if(pendingPreview&&!closing&&!previewCancelled&&trusted&&!cleanupBlocked){pendingPreview=false;BeginInvoke((Action)(async()=>await PreviewFrame()));}
#if GUI_SMOKE
   if(testPreviewDone!=null){var done=testPreviewDone;testPreviewDone=null;done.TrySetResult(success);}
#endif
  }
 }

 void AddMark(){if(!hasFrame||canvas.SelectedRegion.Width<2||canvas.SelectedRegion.Height<2||marks.Count>=8){status.Text="Preview and select a region first (max 8 anchors).";return;}var m=new Mark{Time=shownTime,Region=canvas.SelectedRegion};marks.Add(m);anchors.Items.Add(m);EnableActions();}
 void RequestCancel(){if(previewActive){previewCancelled=true;previewGeneration++;pendingPreview=false;ClearDisplayed();sessionInvalid=true;}try{if(activeCancel!=null&&!File.Exists(activeCancel))File.WriteAllText(activeCancel,"cancel");}catch(Exception e){status.Text=e.Message;}}
 async Task<bool> Prepare(){if(marks.Count==0||!ClosePreviewSession())return false;SetBusy(true);status.Text=L("Preparing and checking video, frames, bytes and crops…","處理並驗證影片、畫格、容量及重點…");cases.Items.Clear();human.Checked=false;activeCancel=Path.Combine(root,"cancel-"+Guid.NewGuid().ToString("N"));EnableActions();try{long n;if(!Int64.TryParse(budget.Text,out n)||n<=0)throw new Exception("Enter positive bytes");var a=new List<string>{"--ffmpeg",f.Text,"--ffprobe",p.Text,"--ffmpeg-sha256",ffhash,"--ffprobe-sha256",fphash,"--max-bytes",n.ToString(),"--at",marks[0].Arg().Split(';')[0],"--region",marks[0].Arg().Split(';')[1],"--out",outDir.Text,"--audio",mute.Checked?"mute":"keep","--metadata",strip.Checked?"strip":"preserve","--encode-mode",two.Checked?"two-pass":"fast","--cancel-file",activeCancel};foreach(var m in marks.Skip(1)){a.Add("--anchor");a.Add(m.Arg());}a.Add("--");a.AddRange(inputs);var r=await Run(a.ToArray());status.Text=r.Code==0?L("Private candidates ready. Human review still required.","私人候選已完成，仍須人工驗收。"):r.Err+" "+r.Out;if(Directory.Exists(outDir.Text)){foreach(var d in Directory.GetDirectories(outDir.Text,"case-*").OrderBy(x=>x))if(File.Exists(Path.Combine(d,"report.json")))cases.Items.Add(new CaseRow{Path=d});}if(cases.Items.Count>0)cases.SelectedIndex=0;return r.Code==0;}catch(Exception e){status.Text=e.Message;return false;}finally{activeCancel=null;SetBusy(false);}}
 async Task<bool> Approve(bool automated){if(!human.Checked||cases.SelectedIndex<0||!ClosePreviewSession())return false;string share=Path.Combine(Path.GetDirectoryName(outDir.Text),"BugClip-share-"+Guid.NewGuid().ToString("N").Substring(0,8));if(!automated){using(var d=new FolderBrowserDialog{Description="Select parent folder for a new SHARE folder"}){if(d.ShowDialog()!=DialogResult.OK)return false;share=Path.Combine(d.SelectedPath,Path.GetFileName(share));}}SetBusy(true);try{var r=await Run("approve","--case",((CaseRow)cases.SelectedItem).Path,"--share-out",share,"--confirm-reviewed","yes");status.Text=r.Code==0?L("Exported share copy: ","已輸出分享副本：")+share:r.Err;return r.Code==0&&File.Exists(Path.Combine(share,"clip.mp4"));}finally{SetBusy(false);}}
 #if GUI_SMOKE
 public async Task<bool> Smoke(string ff,string fp,string clip,string destination,string screenshot){f.Text=ff;p.Text=fp;LoadInputs(new[]{clip});outDir.Text=destination;budget.Text="50000";if(!await Trust(true)||!await PreviewFrame())return false;var d=canvas.DisplayRect();canvas.TestDrag(new Point(d.X+d.Width/16,d.Y+28*d.Height/128),new Point(d.X+194*d.Width/256,d.Y+62*d.Height/128));if(canvas.SelectedRegion.Width<2||canvas.SelectedRegion.Height<2)return false;
 var initial=canvas.SelectedRegion;canvas.TestKey(Keys.Right);if(canvas.SelectedRegion.X!=initial.X+2)return false;canvas.TestKey(Keys.Left);canvas.TestKey(Keys.Shift|Keys.Right);if(canvas.SelectedRegion.Width!=initial.Width+2)return false;canvas.TestKey(Keys.Shift|Keys.Left);if(canvas.SelectedRegion!=initial)return false;
 // Rescale actual form controls (simulated larger layout, no host DPI modification).
 var originalSize=Size;if(!canvas.CanSelect)return false;Scale(new SizeF(1.25f,1.25f));PerformLayout();d=canvas.DisplayRect();canvas.TestDrag(new Point(d.X+d.Width/16,d.Y+28*d.Height/128),new Point(d.X+194*d.Width/256,d.Y+62*d.Height/128));if(Math.Abs(canvas.SelectedRegion.X-initial.X)>2||Math.Abs(canvas.SelectedRegion.Y-initial.Y)>2)return false;Scale(new SizeF(0.8f,0.8f));Size=originalSize;PerformLayout();
 dark.Checked=true;zh.Checked=true;if(go.Text!="建立私人候選"||!dark.Checked||BackColor==Color.White)return false;zh.Checked=false;dark.Checked=false;
 AddMark();if(marks.Count!=1||!await Prepare()||cases.Items.Count!=1)return false;if(approve.Enabled)return false;
 var ffSaved=f.Text;var fpSaved=p.Text;var outSaved=outDir.Text;
 f.Text="<selected trusted FFmpeg executable>";p.Text="<selected trusted FFprobe executable>";outDir.Text="<new private case folder>";trusted=true;EnableActions();
 using(var b=new Bitmap(Width,Height)){DrawToBitmap(b,new Rectangle(0,0,Width,Height));b.Save(screenshot);}
 dark.Checked=true;zh.Checked=true;using(var b=new Bitmap(Width,Height)){DrawToBitmap(b,new Rectangle(0,0,Width,Height));b.Save(Path.Combine(Path.GetDirectoryName(screenshot),Path.GetFileNameWithoutExtension(screenshot)+"-dark-zh.png"));}zh.Checked=false;dark.Checked=false;
 f.Text=ffSaved;p.Text=fpSaved;outDir.Text=outSaved;trusted=true;EnableActions();human.Checked=true;return await Approve(true);}
#endif
}
class Program{
#if GUI_SMOKE
 static void Hidden(Window w,Func<Task> action){Exception failure=null;using(var context=new ApplicationContext()){
  IntPtr handle=w.Handle;
  w.BeginInvoke((Action)(async()=>{try{await action();}catch(Exception ex){failure=ex;}finally{context.ExitThread();}}));Application.Run(context);}
  if(failure!=null)throw failure;
 }
#endif
 [STAThread]static void Main(string[] args){Application.EnableVisualStyles();Application.SetCompatibleTextRenderingDefault(false);var w=new Window();
#if GUI_SMOKE
if(args.Length==3&&args[0]=="--session-smoke"){try{Hidden(w,()=>w.SessionSmoke(args[1],args[2]));Environment.ExitCode=0;}catch(Exception e){File.WriteAllText(args[2]+".error.txt",e.ToString());Environment.ExitCode=2;}finally{w.Close();w.Dispose();}return;}
if(args.Length==3&&args[0]=="--bench"){try{Hidden(w,()=>w.Bench(args[1],args[2]));Environment.ExitCode=0;}catch(Exception e){File.WriteAllText(args[2]+".error.txt",e.ToString());Environment.ExitCode=2;}finally{w.Close();w.Dispose();}return;}
if(args.Length==6&&args[0]=="--smoke"){w.Shown+=async(s,e)=>{bool pass=false;try{pass=await w.Smoke(args[1],args[2],args[3],args[4],args[5]);}catch{}Environment.ExitCode=pass?0:1;w.Close();};}
#endif
Application.Run(w);}
}
