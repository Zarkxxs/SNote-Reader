package local.snotes.companion;

import android.app.*;
import android.content.*;
import android.graphics.Bitmap;
import android.view.*;
import android.widget.*;
import java.io.File;
import java.nio.ByteBuffer;
import java.util.concurrent.*;

final class NativeReader extends LinearLayout {
 private static native int open(String path);
 private static native float ratio(int i);
 private static native byte[] draw(int index,int width,int mode,int weight,String changes);
 // The Rust document is thread-local. Covers use a short-lived worker so
 // the parsed note is released and the active reader stays untouched.
 static boolean cover(File source,File dest){
  FutureTask<Boolean> task=new FutureTask<>(()->{
   System.loadLibrary("snote_reader");
   if(open(source.getPath())<1)return false;
   byte[] data=draw(0,320,0,100,"{}");
   if(data==null||data.length<1280)return false;
   Bitmap bitmap=Bitmap.createBitmap(320,data.length/1280,Bitmap.Config.ARGB_8888);
   try(java.io.FileOutputStream out=new java.io.FileOutputStream(dest)){
    bitmap.copyPixelsFromBuffer(ByteBuffer.wrap(data));
    return bitmap.compress(Bitmap.CompressFormat.JPEG,84,out);
   }finally{bitmap.recycle();}
  });
  new Thread(task,"Note cover").start();
  try{return task.get();}catch(InterruptedException ex){Thread.currentThread().interrupt();return false;}
  catch(ExecutionException ex){return false;}
 }
 private final ExecutorService executor=Executors.newSingleThreadExecutor();
 private final TextView status;
 private final Reader reader;
 private final SharedPreferences prefs;
 private final MainActivity host;
 private boolean single;
 private int mode,weight,editWidth=100;
 private int count;
 private Dialog dialog;

 NativeReader(MainActivity activity,LinearLayout header,SharedPreferences settings,File file,File promoted,Runnable fallback){
  super(activity);
  System.loadLibrary("snote_reader");
  host=activity;
  original=promoted;
  source=file;
  prefs=settings;
  mode=prefs.getInt("nativeColor",0);
  weight=prefs.getInt("nativeWeight",100);
  single=prefs.getBoolean("nativeSingle",false);
  setOrientation(VERTICAL);
  toolbar=header;
  reader=new Reader();
  status=host.text("",13);
  status.setGravity(Gravity.CENTER);
  status.setTextColor(host.muted);
  status.setSingleLine(true);
  status.setMinWidth(host.dp(48));
  status.setOnClickListener(v->reader.step(1/reader.z));
  toolbar.addView(status,new LayoutParams(-2,host.dp(48)));
  menu=host.icon(LibraryIcon.Shape.MORE,"Reader settings",()->options(fallback));
  editButton=host.icon(LibraryIcon.Shape.PEN,"Edit note",this::askEdit);
  toolbar.addView(editButton);toolbar.addView(menu);
  addView(reader,new LayoutParams(-1,0,1));
  executor.execute(()->{
   int n=open(file.getPath());
   if(n==0&&!file.equals(promoted)&&promoted.isFile())n=open(promoted.getPath());
   float[] ratios=new float[n];
   for(int i=0;i<n;i++){
    float r=ratio(i);
    ratios[i]=Float.isFinite(r)&&r>0?r:1.414f;
   }
   try{ink.load(original,n);}catch(Exception ex){ink.lines.clear();inkFailed=true;}
   host.runOnUiThread(()->{
    if(executor.isShutdown())return;
    if(ratios.length==0){fallback.run();return;}
    count=ratios.length;
    reader.reset(ratios);
   });
  });
 }
 private File source,original,base,target;
 private final Handwriting ink=new Handwriting();
 private boolean pan,drawing,saving,inkFailed,pending,writing,leaving,lasso,erasing;
 private int color=0x2563eb,thickness=3;
 private LinearLayout penBar;
 private HorizontalScrollView strip;
 private ImageButton moveButton,panButton,editButton,penButton,eraseButton,lassoButton,widthButton,colorButton,trash;
 private Bitmap photo;
 private String photoData;
 private long expected;
 static final int SAVE_NOTE=310,IMAGE=311;
 private static native String writeDocument(String source,String destination,String strokes);
 private static native byte[] geometry(int page);
 private void notice(String s){Toast.makeText(host,s,Toast.LENGTH_LONG).show();}
 private static void copy(File file,java.io.OutputStream out)throws Exception{
  try(java.io.InputStream in=new java.io.FileInputStream(file)){
   byte[] buf=new byte[65536];int n;while((n=in.read(buf))!=-1)out.write(buf,0,n);
  }
 }
 void exportTo(android.net.Uri dest){
  File file=source.isFile()?source:original;
  executor.execute(()->{
   try(java.io.OutputStream out=host.getContentResolver().openOutputStream(dest,"wt")){
    if(out==null)throw new java.io.IOException("No destination");
    copy(file,out);
    host.runOnUiThread(()->notice("Exported SDOCX"));
   }catch(Exception ex){host.runOnUiThread(()->notice("Export failed: "+ex.getMessage()));}
  });
 }
 private void askEdit(){
  if(count==0||drawing||saving)return;
  if(inkFailed){notice("Unable to load handwriting");return;}
  begin(!source.equals(original)||!original.isFile()||!original.canWrite()||Handwriting.layer(original).exists());
 }
 private void begin(boolean duplicate){
  if(count==0||drawing||saving||inkFailed)return;
  saving=true;menu.setEnabled(false);editButton.setEnabled(false);
  executor.execute(()->{
   File created=null;
   try{
    File from=source.isFile()?source:original;
    File file;
    if(duplicate){
     String title=Cloud.title(original.getName()),folder=Cloud.folderName(original.getName());
     int n=1;
     while(true){
      String suffix=" modified"+(n==1?"":" ("+n+")")+".sdocx";
      String key=Cloud.noteKey(folder,title+suffix);
      if(!Cloud.validKey(key))throw new java.io.IOException("Note name too long");
      file=new File(original.getParentFile(),key);
      if(!new File(file+".edited").exists()&&!new File(file+".copy").exists()&&!host.knownNote(key)&&file.createNewFile())break;
      n++;
     }
    }else{
     file=new File(original+".bak."+System.nanoTime());
     if(!file.createNewFile())throw new java.io.IOException("Cannot create backup");
    }
    created=file;
    try(java.io.FileOutputStream out=new java.io.FileOutputStream(file)){copy(from,out);out.getFD().sync();}
    if(duplicate){
      if(!new File(file+".copy").createNewFile()||!new File(file+".edited").createNewFile())throw new java.io.IOException("Copy name in use");
      base=from;target=file;
    }else{base=file;target=original;}
    expected=target.lastModified();
    host.runOnUiThread(()->{
     saving=false;if(executor.isShutdown())return;
     ((TextView)toolbar.getChildAt(1)).setText(Cloud.title(target.getName()));
     startPen();if(ink.saved>0)changed();
    });
   }catch(Exception e){
    if(created!=null){created.delete();if(duplicate)new File(created+".copy").delete();}
    host.runOnUiThread(()->{saving=false;menu.setEnabled(true);editButton.setEnabled(true);notice(e.getMessage());});
   }
  });
 }
 boolean interceptBack(){
  if(saving)return true;
  if(!drawing)return false;
  finishPen();return true;
 }
 private final Runnable delayed=this::flush;
 private void changed(){
  pending=true;removeCallbacks(delayed);postDelayed(delayed,650);
  editButton.setAlpha(.45f);editButton.setContentDescription("Saving edits");

  reader.invalidate();
 }
 private void refreshPages(){
  reader.generation++;reader.pages.evictAll();reader.failed.clear();reader.busy=false;reader.invalidate();
 }
 void flush(){
  removeCallbacks(delayed);
  if(!drawing||writing||executor.isShutdown())return;
  if(!pending){if(leaving)stopPen();return;}
  if(!leaving&&(reader.stroke!=null||ink.dragging())){postDelayed(delayed,300);return;}
  final String snapshot;
  try{snapshot=ink.encode(editWidth);}catch(Exception e){leaving=false;notice(e.getMessage());return;}
  pending=false;writing=true;
  executor.execute(()->{
   String error;
   try{
    if(target.lastModified()!=expected)throw new java.io.IOException("Note changed outside the editor");
    error=writeDocument(base.getPath(),target.getPath(),snapshot);
    if(error!=null&&error.isEmpty()){
     expected=target.lastModified();
     new File(target+".edited").createNewFile();
    }
   }catch(Exception e){error=e.toString();}
   final String issue=error;
   host.runOnUiThread(()->{
    writing=false;
    if(issue==null||!issue.isEmpty()){
     pending=true;leaving=false;notice("Not saved. Undo or retry: "+issue);return;
    }
    if(pending)flush();
    else{editButton.setAlpha(1f);editButton.setContentDescription("Edits saved");if(leaving)stopPen();}
   });
  });
 }
 private void finishPen(){if(!drawing||leaving)return;if(ink.finishMove(false))pending=true;leaving=true;flush();}
 private void stopPen(){
  saving=true;
  executor.execute(()->{
   int n=open(target.getPath());
   host.runOnUiThread(()->{
    saving=false;leaving=false;
    if(n==0){notice("Could not reopen saved file");return;}
    if(editWidth!=100){weight=100;prefs.edit().putInt("nativeWeight",100).apply();}
    source=original=target;photo=null;photoData=null;ink.saved=0;ink.discard();drawing=false;
    menu.setEnabled(true);editButton.setEnabled(true);editButton.setContentDescription("Edit note");removeView(strip);refreshPages();
   });
  });
 }
 private ImageButton tool(LibraryIcon.Shape shape,String label,Runnable tap){
  ImageButton b=host.icon(shape,label,()->{if(!leaving&&!saving)tap.run();});
  penBar.addView(b,new LayoutParams(host.dp(43),host.dp(46)));return b;
 }
 private void tools(){
  if(penButton==null)return;
  penButton.setImageDrawable(new LibraryIcon(LibraryIcon.Shape.PEN,color|0xff000000));
  colorButton.setImageDrawable(new LibraryIcon(LibraryIcon.Shape.COLOR,color|0xff000000));
  widthButton.setImageDrawable(new LibraryIcon(LibraryIcon.Shape.WIDTH,host.ink).width(thickness));
  panButton.setBackground(host.background(pan?host.chip:0,10));
  moveButton.setBackground(host.background(ink.moving?host.chip:0,10));
  penButton.setBackground(host.background(!ink.moving&&!pan&&!erasing&&!lasso&&photo==null?host.chip:0,10));
  eraseButton.setBackground(host.background(erasing?host.chip:0,10));
  lassoButton.setBackground(host.background(lasso?host.chip:0,10));
  trash.setVisibility(ink.selection.isEmpty()&&ink.selectedPhoto==null?GONE:VISIBLE);
  trash.setContentDescription(ink.selectedPhoto==null?"Delete selected strokes":"Delete image");
  reader.invalidate();
 }
 private void mode(int tool){ink.finishMove(true);ink.moving=tool==4;if(!ink.moving)ink.selectedPhoto=null;ink.loop=null;ink.selection.clear();photo=null;photoData=null;pan=tool==3;lasso=tool==2;erasing=tool==1;tools();reader.invalidate();}
 private void chooseColor(){
  int[] colors={0x2563eb,0xe63838,0x151515,0xffffff,0x20bb82,0x8048dc,0xff922b,0xee509a};
  GridLayout grid=new GridLayout(host);grid.setColumnCount(4);grid.setPadding(host.dp(16),host.dp(8),host.dp(16),host.dp(16));
  AlertDialog d=new AlertDialog.Builder(host).setTitle(ink.selection.isEmpty()?"Pen color":"Selection color").setView(grid).create();
  for(int c:colors){
   ImageButton b=host.icon(LibraryIcon.Shape.COLOR,String.format("#%06X",c),()->{
     color=c;if(!ink.selection.isEmpty()){ink.apply(c);changed();}mode(0);d.dismiss();
   });
   b.setImageDrawable(new LibraryIcon(LibraryIcon.Shape.COLOR,c|0xff000000));b.setBackground(host.background(host.chip,20));
   grid.addView(b,host.dp(48),host.dp(48));
  }
  d.show();
 }
 private void startPen(){
  editWidth=100;drawing=true;reader.fling.forceFinished(true);reader.cancelTurn();
  strip=new HorizontalScrollView(host);strip.setFillViewport(true);strip.setHorizontalScrollBarEnabled(false);
  penBar=new LinearLayout(host);penBar.setGravity(Gravity.CENTER);strip.addView(penBar);
  panButton=tool(LibraryIcon.Shape.PAN,"Pan and zoom",()->mode(3));
  penButton=tool(LibraryIcon.Shape.PEN,"Pen",()->mode(0));
  eraseButton=tool(LibraryIcon.Shape.RUBBER,"Erase stroke",()->mode(1));
  lassoButton=tool(LibraryIcon.Shape.LASSO,"Select enclosed strokes",()->mode(2));
  trash=tool(LibraryIcon.Shape.TRASH,"Delete selected",()->{if(ink.selectedPhoto!=null){ink.deletePhoto();mode(4);}else{ink.apply(-1);mode(0);}changed();});
  colorButton=tool(LibraryIcon.Shape.COLOR,"Color",this::chooseColor);
  widthButton=tool(LibraryIcon.Shape.WIDTH,"Stroke width",()->{
    LinearLayout choices=new LinearLayout(host);choices.setGravity(Gravity.CENTER);
    LinearLayout panel=new LinearLayout(host);panel.setOrientation(VERTICAL);
    panel.setPadding(host.dp(22),host.dp(16),host.dp(22),host.dp(12));
    panel.addView(caption("Pen size"));panel.addView(choices);
    divider(panel);
    TextView label=caption("All handwriting  "+editWidth+"%");
    panel.addView(label);
    SeekBar scale=new SeekBar(host);scale.setMax(40);scale.setProgress((editWidth-50)/5);scale.setMinimumHeight(host.dp(48));
    scale.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener(){
     public void onProgressChanged(SeekBar b,int p,boolean user){label.setText("All handwriting  "+(50+5*p)+"%");}
     public void onStartTrackingTouch(SeekBar b){}
     public void onStopTrackingTouch(SeekBar b){}
    });
    panel.addView(scale);
    panel.addView(host.text("Applies to all pages and saves to this note.",13));
    AlertDialog d=new AlertDialog.Builder(host).setView(panel).setNegativeButton("Cancel",null)
     .setPositiveButton("Apply",(dialog,which)->{
      int value=50+5*scale.getProgress();
      if(value!=editWidth){editWidth=value;changed();}
     }).create();
    for(int size:new int[]{2,3,6}){
     ImageButton b=host.icon(LibraryIcon.Shape.WIDTH,"Width "+size,()->{thickness=size;mode(0);d.dismiss();});
     b.setImageDrawable(new LibraryIcon(LibraryIcon.Shape.WIDTH,host.ink).width(size));choices.addView(b);
    }
    d.show();
  });
  moveButton=tool(LibraryIcon.Shape.MOVE_PHOTO,"Edit images",()->{mode(4);notice("Select an image and drag a corner to resize");});
  tool(LibraryIcon.Shape.PHOTO,"Insert image",()->host.startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("image/*"),IMAGE));
  tool(LibraryIcon.Shape.UNDO,"Undo",()->{ink.undo();mode(0);changed();});
  tool(LibraryIcon.Shape.CHECK,"Finish editing",this::finishPen);
  addView(strip,new LayoutParams(-1,-2));mode(0);refreshPages();
 }
 void importImage(android.net.Uri uri){
  if(!drawing)return;
  executor.execute(()->{
   try{
    android.graphics.BitmapFactory.Options opts=new android.graphics.BitmapFactory.Options();
    opts.inJustDecodeBounds=true;
    try(java.io.InputStream in=host.getContentResolver().openInputStream(uri)){android.graphics.BitmapFactory.decodeStream(in,null,opts);}
    opts.inSampleSize=1;while(Math.max(opts.outWidth,opts.outHeight)/opts.inSampleSize>2048)opts.inSampleSize*=2;
    opts.inJustDecodeBounds=false;
    Bitmap b;
    try(java.io.InputStream in=host.getContentResolver().openInputStream(uri)){b=android.graphics.BitmapFactory.decodeStream(in,null,opts);}
    java.io.ByteArrayOutputStream bytes=new java.io.ByteArrayOutputStream();
    if(b==null||!b.compress(Bitmap.CompressFormat.PNG,100,bytes))throw new java.io.IOException();
    String data=android.util.Base64.encodeToString(bytes.toByteArray(),android.util.Base64.NO_WRAP);
    host.runOnUiThread(()->{if(drawing){mode(0);photo=b;photoData=data;tools();notice("Tap the page to place the image");}});
   }catch(Exception e){host.runOnUiThread(()->notice("Cannot read this image"));}
  });
 }

 private final LinearLayout toolbar;
 private final ImageButton menu;

 private Button control(String title, Runnable action) {
  Button b=host.button(title,action);
  b.setPadding(host.dp(3),0,host.dp(3),0);
  b.setMinWidth(0);
  b.setMinimumWidth(0);
  b.setMinHeight(host.dp(44));
  return b;
 }

 private void slot(LinearLayout row, View child) {
  LayoutParams lp=new LayoutParams(0,-2,1);
  lp.setMargins(host.dp(3),0,host.dp(3),0);
  row.addView(child,lp);
 }

 private void divider(LinearLayout panel) {
  View line=new View(host);
  line.setBackgroundColor(host.outline);
  panel.addView(line,new LayoutParams(-1,1));
 }

 private TextView caption(String name) {
  TextView label=host.text(name,15);
  label.setTypeface(android.graphics.Typeface.create("sans-serif-medium",0));
  return label;
 }

 private void outline(Button button,boolean selected) {
  int tint=selected?host.accent:host.outline;
  int fill=selected?android.graphics.Color.argb(28,android.graphics.Color.red(tint),
    android.graphics.Color.green(tint),android.graphics.Color.blue(tint)):0;
  android.graphics.drawable.GradientDrawable bg=host.background(fill,7);
  bg.setStroke(host.dp(1),tint);
  button.setBackground(new android.graphics.drawable.RippleDrawable(
   android.content.res.ColorStateList.valueOf(host.chip),bg,null));
  button.setSelected(selected);
  button.setTextColor(selected?host.accent:host.ink);
  button.setTextSize(13);
 }

 private boolean stack(){
  return getResources().getConfiguration().screenWidthDp<350 ||
   getResources().getConfiguration().fontScale>1.1f;
 }

 private LinearLayout setting(LinearLayout panel,TextView name,View controls) {
  divider(panel);
  LinearLayout line=new LinearLayout(host);
  line.setGravity(Gravity.CENTER_VERTICAL);
  line.setPadding(0,host.dp(10),0,host.dp(10));
  line.setOrientation(stack()?VERTICAL:HORIZONTAL);
  name.setPadding(0,0,0,stack()?host.dp(7):0);
  boolean inkRow=controls instanceof SeekBar;
  line.addView(name,new LayoutParams(stack()?-1:host.dp(inkRow?131:87),-2));
  line.addView(controls,stack()?new LayoutParams(-1,-2):new LayoutParams(0,-2,1));
  panel.addView(line);
  return line;
 }

 private int[] choices(LinearLayout panel,String title,String[] labels,int initial) {
  LinearLayout row=new LinearLayout(host);
  int[] value={initial};
  for(int i=0;i<labels.length;i++){
   final int index=i;
   Button item=control(labels[i],()->{
    value[0]=index;
    for(int j=0;j<row.getChildCount();j++)outline((Button)row.getChildAt(j),j==index);
   });
   outline(item,i==initial);
   slot(row,item);
  }
  setting(panel,caption(title),row);
  return value;
 }

 private void options(Runnable fallback) {
  if(count==0)return;
  LinearLayout panel=new LinearLayout(host);
  panel.setOrientation(VERTICAL);
  int pad=host.dp(16);
  panel.setPadding(pad,host.dp(10),pad,pad);
  panel.setBackground(host.background(host.paper,20));
  View grip=new View(host);
  grip.setBackground(host.background(host.outline,2));
  LayoutParams gripSize=new LayoutParams(host.dp(36),host.dp(4));
  gripSize.gravity=Gravity.CENTER_HORIZONTAL;
  gripSize.bottomMargin=host.dp(8);
  panel.addView(grip,gripSize);
  LinearLayout header=new LinearLayout(host);
  header.setPadding(0,0,0,host.dp(8));
  header.setGravity(Gravity.CENTER_VERTICAL);
  TextView heading=caption("Reading view");heading.setTextSize(21);
  header.addView(heading,new LayoutParams(0,-2,1));
  Button done=host.button("Apply",()->{});
  host.buttonStyle(done,host.paper,host.accent,8);
  header.addView(done);
  panel.addView(header);
  if(!inkFailed&&count>0)panel.addView(control("Edit a copy",()->{dialog.dismiss();begin(true);}));
  panel.addView(control("Export SDOCX",()->{dialog.dismiss();host.startActivityForResult(new Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("application/octet-stream").putExtra(Intent.EXTRA_TITLE,Cloud.filename(original.getName())),SAVE_NOTE);}));

  LinearLayout zoom=new LinearLayout(host);
  zoom.setGravity(Gravity.CENTER_VERTICAL);
  divider(panel);zoom.setPadding(0,host.dp(10),0,host.dp(10));
  TextView level=caption("");
  Runnable refresh=()->level.setText("Zoom  "+Math.round(reader.z*100)+"%");
  refresh.run();
  zoom.addView(level,new LayoutParams(0,-2,1));
  for(String name:new String[]{"\u2212","Fit","+"}){
   float factor=name.equals("Fit")?0:name.startsWith("+")?1.25f:.8f;
   Button b=control(name.trim(),()->{
    reader.step(factor==0?1/reader.z:factor);
    refresh.run();
   });
   outline(b,false);
   b.setContentDescription(factor==0?"Fit width":factor>1?"Zoom in":"Zoom out");
   LayoutParams lp=new LayoutParams(host.dp(48),host.dp(48));
   lp.leftMargin=host.dp(4);
   zoom.addView(b,lp);
  }
  panel.addView(zoom);
  int[] layout=choices(panel,"Layout",new String[]{"Scroll","Single page"},single?1:0);
  int[] color=choices(panel,"Page color",new String[]{"Original","Light","Dark"},mode);
  TextView label=caption("Ink width  "+weight+"%");
  SeekBar slider=new SeekBar(host);
  slider.setMax(60);
  slider.setProgress((weight-50)/5);
  slider.setThumbTintList(android.content.res.ColorStateList.valueOf(host.accent));
  slider.setProgressTintList(android.content.res.ColorStateList.valueOf(host.accent));
  slider.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener(){
   public void onProgressChanged(SeekBar s,int p,boolean user){label.setText("Ink width  "+(50+5*p)+"%");}
   public void onStartTrackingTouch(SeekBar s){}
   public void onStopTrackingTouch(SeekBar s){}
  });
  slider.setMinimumHeight(host.dp(48));
  setting(panel,label,slider);
  divider(panel);
  LinearLayout foot=new LinearLayout(host);foot.setGravity(Gravity.CENTER_VERTICAL);
  TextView hint=host.text("Preview only. These changes won't be saved to the note.",12);
  hint.setTextColor(host.muted);
  foot.addView(hint,new LayoutParams(0,-2,1));
  Button classic=control("Use classic viewer",()->{dialog.dismiss();fallback.run();});
  host.buttonStyle(classic,host.paper,host.accent,12);
  classic.setTextSize(12);foot.addView(classic);panel.addView(foot);
  done.setOnClickListener(v->{
   boolean paged=layout[0]==1;
   int newWeight=50+slider.getProgress()*5;
   boolean redraw=mode!=color[0]||weight!=newWeight;
   boolean relayout=single!=paged;
   int page=reader.currentPage();
   single=paged;mode=color[0];weight=newWeight;
   prefs.edit().putBoolean("nativeSingle",single).putInt("nativeColor",mode).putInt("nativeWeight",weight).apply();
   if(redraw){
    reader.generation++;reader.busy=false;reader.pages.evictAll();reader.failed.clear();
    reader.invalidate();
   }
   if(relayout){
    reader.go(page);
   }
   dialog.dismiss();
  });
  ScrollView scroll=new ScrollView(host);
  scroll.addView(panel);
  dialog=new Dialog(host);
  dialog.requestWindowFeature(Window.FEATURE_NO_TITLE);
  dialog.setContentView(scroll);
  dialog.setCanceledOnTouchOutside(true);
  Window window=dialog.getWindow();
  window.setBackgroundDrawable(new android.graphics.drawable.ColorDrawable(0));
  window.setGravity(Gravity.BOTTOM);
  window.setDimAmount(.32f);
  dialog.show();
  window.setLayout(Math.min(host.dp(520),getResources().getDisplayMetrics().widthPixels),-2);
  grip.setOnTouchListener(new View.OnTouchListener(){
   float start;
   public boolean onTouch(View view,MotionEvent e){
    if(e.getAction()==MotionEvent.ACTION_DOWN)start=e.getRawY();
    if(e.getAction()==MotionEvent.ACTION_UP&&e.getRawY()-start>host.dp(40))dialog.dismiss();
    return true;
   }
  });
 }
 void close(){
  toolbar.removeView(status);
  toolbar.removeView(editButton);toolbar.removeView(menu);
  if(dialog!=null)dialog.dismiss();
  reader.cancelTurn();reader.generation++;reader.fling.forceFinished(true);
  reader.removeCallbacks(reader.settle);reader.pages.evictAll();
  removeCallbacks(delayed);executor.shutdown();
 }
 class Reader extends android.view.View {
  final android.widget.OverScroller fling=new OverScroller(host);
  final android.graphics.Paint paint=new android.graphics.Paint(android.graphics.Paint.FILTER_BITMAP_FLAG);
  final android.util.LruCache<Integer,Bitmap> pages=new android.util.LruCache<Integer,Bitmap>(
   (int)Math.min(80L<<20,Runtime.getRuntime().maxMemory()/3)){
    protected int sizeOf(Integer k,Bitmap b){return b.getByteCount();}
  };
  final java.util.HashSet<Integer> failed=new java.util.HashSet<>();
  float[] top={0};
  float x,y,z=1;
  int generation,selectedPage;
  boolean busy,scaled,settled=true;
  final Runnable settle=()->{settled=true;invalidate();};
  Reader(){super(NativeReader.this.host);setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_YES);setBackgroundColor(host.paper);pinch.setQuickScaleEnabled(false);}
  void reset(float[] ratios){
   generation++;busy=false;pages.evictAll();failed.clear();fling.forceFinished(true);
   x=y=0;z=1;selectedPage=0;
   top=new float[ratios.length+1];
   for(int i=0;i<ratios.length;i++)top[i+1]=top[i]+ratios[i]+.016f;
   invalidate();
  }
  float ratio(int i){return top[i+1]-top[i]-.016f;}
  float pageWidth(int i){return Math.min(getWidth(),getHeight()/ratio(i))*z;}
  float width(){return single&&count>0?pageWidth(selectedPage):getWidth()*z;}
  int currentPage(){return single?selectedPage:at(y+getHeight()/2f);}
  float shift,releaseSpeed;
  boolean horizontal,dragged;
  android.animation.ValueAnimator turn;

  void cancelTurn(){
   if(turn!=null){
    turn.removeAllListeners();
    turn.cancel();
    turn=null;
   }
   shift=0;
  }

  void go(int page){
   cancelTurn();
   fling.forceFinished(true);
   selectedPage=Math.max(0,Math.min(count-1,page));
   move(single?maxX()/2f:0,single?0:top[selectedPage]*width());
  }
  int maxY(){
   float height=single&&count>0?ratio(selectedPage)*width():top[top.length-1]*width();
   return Math.max(0,Math.round(height)-getHeight());
  }
  int maxX(){return Math.max(0,Math.round(width()-getWidth()));}
  void move(float a,float b){
   x=Math.max(0,Math.min(maxX(),a));y=Math.max(0,Math.min(maxY(),b));invalidate();
  }

  // Consume horizontal motion inside a zoomed page before dragging the next page in.
  void drag(float dx,float dy){
   if(shift!=0){
    float next=shift-dx;
    if(next*shift>0){setShift(next);return;}
    shift=0;
    dx=-next;
   }
   float desired=x+dx;
   move(desired,y+dy);
   if(horizontal&&desired!=x)setShift(x-desired);
  }
  void setShift(float value){
   boolean end=value>0?selectedPage==0:selectedPage==count-1;
   float limit=end?host.dp(28):getWidth();
   shift=Math.max(-limit,Math.min(limit,value));
   invalidate();
  }
  void finishTurn(boolean cancel){
   int delta=shift<0?1:-1;
   boolean fast=Math.abs(releaseSpeed)>host.dp(480)&&releaseSpeed*shift>0;
   boolean advance=!cancel&&selectedPage+delta>=0&&selectedPage+delta<count
    &&(Math.abs(shift)>getWidth()*.24f||fast&&Math.abs(shift)>host.dp(12));
   float target=advance?-delta*getWidth():0;
   turn=android.animation.ValueAnimator.ofFloat(shift,target);
   turn.setDuration(140+Math.round(110*Math.abs(target-shift)/Math.max(1,getWidth())));
   turn.setInterpolator(new android.view.animation.DecelerateInterpolator(1.5f));
   turn.addUpdateListener(animation->{shift=(Float)animation.getAnimatedValue();invalidate();});
   turn.addListener(new android.animation.AnimatorListenerAdapter(){
    public void onAnimationEnd(android.animation.Animator animation){
     turn=null;shift=0;
     if(advance)go(selectedPage+delta);
     else invalidate();
    }
   });
   turn.start();
  }
  void zoom(float factor,float a,float b){
   float old=z;
   float left=single?Math.max(0,(getWidth()-width())/2):0;
   float above=single&&count>0?Math.max(0,(getHeight()-ratio(selectedPage)*width())/2):0;
   z=Math.max(1,Math.min(5,z*factor));
   move((x+a-left)*z/old-a,(y+b-above)*z/old-b);
   settled=false;removeCallbacks(settle);postDelayed(settle,220);
  }
  void step(float factor){cancelTurn();fling.forceFinished(true);zoom(factor,getWidth()/2f,getHeight()/2f);}
  final ScaleGestureDetector pinch=new ScaleGestureDetector(host,
   new ScaleGestureDetector.SimpleOnScaleGestureListener(){
    public boolean onScale(ScaleGestureDetector d){
     scaled=true;zoom(d.getScaleFactor(),d.getFocusX(),d.getFocusY());return true;
    }
   });
  final GestureDetector gestures=new GestureDetector(host,
   new GestureDetector.SimpleOnGestureListener(){
    public boolean onDown(MotionEvent e){
     fling.forceFinished(true);scaled=dragged=horizontal=false;releaseSpeed=0;
     return true;
    }
    public boolean onDoubleTap(MotionEvent e){zoom(z>1?1/z:2,e.getX(),e.getY());return true;}
    public boolean onScroll(MotionEvent a,MotionEvent b,float dx,float dy){
     if(scaled||pinch.isInProgress())return true;
     if(!dragged){horizontal=Math.abs(dx)>Math.abs(dy)*1.15f;dragged=true;}
     if(single)drag(dx,dy);
     else move(x+dx,y+dy);
     return true;
    }
    public boolean onFling(MotionEvent a,MotionEvent b,float vx,float vy){
     if(scaled)return true;
     if(single&&shift!=0){releaseSpeed=vx;return true;}
     fling.fling((int)x,(int)y,(int)-vx,(int)-vy,0,maxX(),0,maxY());
     postInvalidateOnAnimation();return true;
    }
   });
  Handwriting.Line stroke;
  float leftEdge,topEdge,strokeWidth,strokeHeight;
  int erasePage=-1;
  float eraseX,eraseY;
  private void drawInput(MotionEvent e){
   if(saving||leaving)return;
   int action=e.getActionMasked();
   if(action==MotionEvent.ACTION_DOWN){
    stroke=null;erasePage=-1;
    int i=single?selectedPage:at(y+e.getY());
    if(i<0||i>=count||pages.get(i)==null)return;
    strokeWidth=width();strokeHeight=strokeWidth*ratio(i);
    leftEdge=single&&strokeWidth<=getWidth()?(getWidth()-strokeWidth)/2:-x;
    topEdge=single?(strokeHeight<=getHeight()?(getHeight()-strokeHeight)/2:-y):top[i]*strokeWidth-y;
    if(e.getX()<leftEdge||e.getX()>leftEdge+strokeWidth||e.getY()<topEdge||e.getY()>topEdge+strokeHeight)return;
    if(photo!=null){
     float w=Math.min(.45f,.85f*strokeHeight/strokeWidth*photo.getWidth()/photo.getHeight());
     float h=w*strokeWidth/strokeHeight*photo.getHeight()/photo.getWidth();
     float a=Math.min(1-w,Math.max(0,(e.getX()-leftEdge)/strokeWidth-w/2));
     float b=Math.min(1-h,Math.max(0,(e.getY()-topEdge)/strokeHeight-h/2));
     ink.image(new Handwriting.Photo(i,new android.graphics.RectF(a,b,a+w,b+h),photo,photoData));mode(4);changed();notice("Drag to move or drag a corner to resize");return;
    }
    if(ink.moving){
     ink.startMove(i,(e.getX()-leftEdge)/strokeWidth,(e.getY()-topEdge)/strokeHeight,strokeWidth,strokeHeight,host.dp(20));tools();
     return;
    }
    if(erasing||e.getToolType(0)==MotionEvent.TOOL_TYPE_ERASER){
     erasePage=i;eraseX=e.getX()-leftEdge;eraseY=e.getY()-topEdge;
    }else if(lasso){
     stroke=ink.loop=new Handwriting.Line(i,0x358aff,2);ink.selection.clear();tools();
    }else {stroke=new Handwriting.Line(i,color,thickness);ink.add(stroke);}
   }
   if(ink.moving){
    boolean cancel=action==MotionEvent.ACTION_CANCEL||action==MotionEvent.ACTION_POINTER_DOWN;
    if(!cancel)ink.moveTo((e.getX()-leftEdge)/strokeWidth,(e.getY()-topEdge)/strokeHeight);
    if((cancel||action==MotionEvent.ACTION_UP)&&ink.finishMove(cancel))changed();
    invalidate();return;
   }
   if(erasePage>=0){
    boolean cancel=action==MotionEvent.ACTION_CANCEL||action==MotionEvent.ACTION_POINTER_DOWN;
    if(!cancel)for(int j=0;j<=e.getHistorySize();j++){
     float x=(j==e.getHistorySize()?e.getX():e.getHistoricalX(j))-leftEdge;
     float y=(j==e.getHistorySize()?e.getY():e.getHistoricalY(j))-topEdge;
     ink.erase(erasePage,eraseX,eraseY,x,y,strokeWidth,strokeHeight,host.dp(9),editWidth);
     eraseX=x;eraseY=y;
    }
    if(cancel||action==MotionEvent.ACTION_UP){if(ink.finishErase(cancel))changed();erasePage=-1;}
    invalidate();return;
   }
   if(stroke==null)return;
   if(action==MotionEvent.ACTION_CANCEL||action==MotionEvent.ACTION_POINTER_DOWN){
    if(lasso)ink.loop=null;else ink.undo();stroke=null;invalidate();return;
   }
   for(int j=0;j<=e.getHistorySize();j++){
    float px=j==e.getHistorySize()?e.getX():e.getHistoricalX(j);
    float py=j==e.getHistorySize()?e.getY():e.getHistoricalY(j);
    float a=Math.min(1,Math.max(0,(px-leftEdge)/strokeWidth)),b=Math.min(1,Math.max(0,(py-topEdge)/strokeHeight));
    int n=stroke.points.size();
    if(n==0||stroke.points.get(n-1)[0]!=a||stroke.points.get(n-1)[1]!=b)stroke.add(a,b);
   }
   if(action==MotionEvent.ACTION_UP){
    stroke=null;
    if(lasso){ink.select();tools();notice(ink.selection.size()+" strokes selected");}
    else changed();
   }
   invalidate();
  }
  public boolean onTouchEvent(MotionEvent e){
   if(drawing&&!pan){drawInput(e);return true;}
   int action=e.getActionMasked();
   if(action==MotionEvent.ACTION_DOWN&&turn!=null){
    turn.end();
   }
   if(action==MotionEvent.ACTION_POINTER_DOWN){
    scaled=true;cancelTurn();invalidate();
   }
   pinch.onTouchEvent(e);gestures.onTouchEvent(e);
   if(single&&shift!=0&&(action==MotionEvent.ACTION_UP||action==MotionEvent.ACTION_CANCEL))
    finishTurn(action==MotionEvent.ACTION_CANCEL);
   return true;
  }
  public boolean performAccessibilityAction(int action,android.os.Bundle args){
   if(single&&count>0&&(action==4096||action==8192)){
    int target=selectedPage+(action==4096?1:-1);
    if(target<0||target>=count)return false;
    go(target);return true;
   }
   return super.performAccessibilityAction(action,args);
  }
  public void onInitializeAccessibilityNodeInfo(android.view.accessibility.AccessibilityNodeInfo info){
   super.onInitializeAccessibilityNodeInfo(info);
   if(single&&count>0){
    info.setScrollable(true);
    if(selectedPage<count-1)info.addAction(android.view.accessibility.AccessibilityNodeInfo.AccessibilityAction.ACTION_SCROLL_FORWARD);
    if(selectedPage>0)info.addAction(android.view.accessibility.AccessibilityNodeInfo.AccessibilityAction.ACTION_SCROLL_BACKWARD);
   }
  }
  void drawSingle(android.graphics.Canvas c,int i,float offset){
   if(i<0||i>=count)return;
   request(i,960);
   float w=pageWidth(i),h=w*ratio(i);
   float left=i==selectedPage&&w>getWidth()?-x:(getWidth()-w)/2;
   float above=h<=getHeight()?(getHeight()-h)/2:i==selectedPage?-y:0;
   c.save();
   c.translate(offset,0);
   c.clipRect(0,0,getWidth(),getHeight());
   Bitmap bitmap=pages.get(i);
   if(bitmap!=null){c.drawBitmap(bitmap,null,new android.graphics.RectF(left,above,left+w,above+h),paint);ink.draw(c,i,left,above,w,h,drawing?editWidth:weight,mode);}
   else{
    paint.setColor(host.muted);
    paint.setTextSize(host.dp(15));
    String message=(failed.contains(i)?"Cannot render page ":"Loading page ")+(i+1);
    c.drawText(message,(getWidth()-paint.measureText(message))/2,getHeight()/2f,paint);
   }
   c.restore();
  }
  public void computeScroll(){
   if(fling.computeScrollOffset()){move(fling.getCurrX(),fling.getCurrY());postInvalidateOnAnimation();}
  }
  protected void onSizeChanged(int w,int h,int old,int oh){
   cancelTurn();fling.forceFinished(true);if(old>0){if(single)move(maxX()/2f,y*h/Math.max(1,oh));else move(x*w/old,y*w/old);}
  }
  int at(float sy){
   int pos=java.util.Arrays.binarySearch(top,sy/width());
   return Math.min(top.length-2,Math.max(0,pos<0?-pos-2:pos));
  }
  void request(int i,int wanted){
   if(executor.isShutdown()||busy||i<0||i>=top.length-1||failed.contains(i))return;
   float ratio=top[i+1]-top[i]-.016f;
   final int w=Math.min(wanted,(int)Math.min(8100/ratio,Math.sqrt(Math.min(7900000,pages.maxSize()/10)/ratio)));
   Bitmap prev=pages.get(i);
   if(prev!=null&&prev.getWidth()>=w)return;
   busy=true;
   int ticket=generation,color=mode,inkWidth=drawing?100:weight;
   String edits=drawing?"live":"{}";
   boolean extract=drawing&&!ink.original.containsKey(i);
   executor.execute(()->{
    Bitmap result=null;
    try{
     if(extract){
      byte[] bytes=geometry(i);
      if(bytes!=null){
       java.util.ArrayList<Handwriting.Photo> pictures=new java.util.ArrayList<>();
       java.util.ArrayList<Handwriting.Line> geometry=Handwriting.unpack(i,bytes,pictures);
       post(()->{if(ticket==generation&&!ink.original.containsKey(i)){ink.original.put(i,geometry);ink.images.addAll(pictures);}});
      }else throw new IllegalStateException("Could not read ink");
     }
     byte[] data=w<320?null:NativeReader.draw(i,w,color,inkWidth,edits);
     if(data!=null){
      result=Bitmap.createBitmap(w,data.length/(4*w),Bitmap.Config.ARGB_8888);
      result.copyPixelsFromBuffer(ByteBuffer.wrap(data));
     }
    }catch(OutOfMemoryError|RuntimeException error){result=null;}
    Bitmap ready=result;
    post(()->{
     if(ticket!=generation)return;
     busy=false;
     if(ready==null||ready.getByteCount()>pages.maxSize())failed.add(i);
     else pages.put(i,ready);
     invalidate();
    });
   });
  }
  protected void onDraw(android.graphics.Canvas c){
   if(top.length<2)return;
   float w=width();
   int first=at(y),last=at(y+getHeight());
   int center=currentPage();
   String title=(center+1)+" / "+count;
   if(!title.contentEquals(status.getText())){
    status.setText(title);
    status.setContentDescription("Page "+(center+1)+" of "+count+". Tap to fit width");
   }
   request(center,960);
   if(single){
    drawSingle(c,center,shift);
    if(shift<0)drawSingle(c,center+1,getWidth()+shift);
    if(shift>0)drawSingle(c,center-1,shift-getWidth());
    if(shift==0&&settled&&z>1)request(center,Math.min(2048,Math.round(w)));
    if(pages.maxSize()-pages.size()>6000000){
     request(center+1,960);request(center-1,960);
    }
    return;
   }
   for(int i=first;i<=last;i++){
    request(i,960);
    float offset=0;
    float a=(top[i]-offset)*w-y,b=(top[i+1]-offset-.016f)*w-y;
    Bitmap page=pages.get(i);
    if(page!=null){c.drawBitmap(page,null,new android.graphics.RectF(-x,a,w-x,b),paint);ink.draw(c,i,-x,a,w,b-a,drawing?editWidth:weight,mode);}
    else{
     paint.setColor(host.ink);paint.setTextSize(16*getResources().getDisplayMetrics().scaledDensity);
     c.drawText((failed.contains(i)?"Cannot render page ":"Loading page ")+(i+1),32,Math.max(60,a+60),paint);
    }
   }
   if(settled&&z>1&&fling.isFinished()){
    int target=Math.min(2048,Math.round(w));
    request(center,target);
    for(int i=first;i<=last;i++)request(i,target);
   }
   if(fling.isFinished()&&pages.maxSize()-pages.size()>6000000){
    request(last+1,960);request(first-1,960);request(last+2,960);
   }
  }
 }
}
