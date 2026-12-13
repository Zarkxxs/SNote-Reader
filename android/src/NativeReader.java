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
 private static native byte[] draw(int index,int width,int mode,int weight);
 private final ExecutorService executor=Executors.newSingleThreadExecutor();
 private final TextView status;
 private final Reader reader;
 private final SharedPreferences prefs;
 private final MainActivity host;
 private boolean single;
 private int mode,weight;
 private int count;
 private AlertDialog dialog;

 NativeReader(MainActivity activity,LinearLayout header,SharedPreferences settings,File file,File promoted,Runnable fallback){
  super(activity);
  System.loadLibrary("snote_reader");
  host=activity;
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
  toolbar.addView(menu);
  addView(reader,new LayoutParams(-1,0,1));
  pager=new LinearLayout(host);
  previous=control("Previous",()->reader.jump(-1));
  next=control("Next",()->reader.jump(1));
  slot(pager,previous);
  slot(pager,next);
  pager.setVisibility(single?VISIBLE:GONE);
  addView(pager);
  executor.execute(()->{
   int n=open(file.getPath());
   if(n==0&&!file.equals(promoted)&&promoted.isFile())n=open(promoted.getPath());
   float[] ratios=new float[n];
   for(int i=0;i<n;i++){
    float r=ratio(i);
    ratios[i]=Float.isFinite(r)&&r>0?r:1.414f;
   }
   host.runOnUiThread(()->{
    if(executor.isShutdown())return;
    if(ratios.length==0){fallback.run();return;}
    count=ratios.length;
    reader.reset(ratios);
   });
  });
 }
 private final LinearLayout toolbar;
 private final LinearLayout pager;
 private final ImageButton menu;
 private final Button previous, next;

 private Button control(String title, Runnable action) {
  Button b=host.button(title,action);
  b.setPadding(host.dp(6),0,host.dp(6),0);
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

 private int[] choices(LinearLayout panel,String title,String[] labels,int initial) {
  TextView caption=host.text(title,14);
  caption.setPadding(0,host.dp(16),0,host.dp(8));
  panel.addView(caption);
  LinearLayout row=new LinearLayout(host);
  int[] value={initial};
  for(int i=0;i<labels.length;i++){
   final int index=i;
   Button item=control(labels[i],()->{
    value[0]=index;
    highlight(row,index);
   });
   slot(row,item);
  }
  highlight(row,initial);
  panel.addView(row);
  return value;
 }

 private void highlight(LinearLayout row,int selected) {
  for(int i=0;i<row.getChildCount();i++){
   Button b=(Button)row.getChildAt(i);
   b.setSelected(i==selected);
   host.buttonStyle(b,i==selected?host.accent:host.chip,i==selected?host.onAccent:host.ink,12);
  }
 }

 private void options(Runnable fallback) {
  if(count==0)return;
  LinearLayout panel=new LinearLayout(host);
  panel.setOrientation(VERTICAL);
  int pad=host.dp(18);
  panel.setPadding(pad,pad,pad,pad);
  panel.setBackground(host.background(host.paper,20));
  LinearLayout header=new LinearLayout(host);
  header.setGravity(Gravity.CENTER_VERTICAL);
  header.addView(host.text("Reading view",20),new LayoutParams(0,-2,1));
  Button done=host.button("Apply",()->{});
  host.buttonStyle(done,host.accent,host.onAccent,20);
  header.addView(done);
  panel.addView(header);

  LinearLayout zoom=new LinearLayout(host);
  zoom.setGravity(Gravity.CENTER_VERTICAL);
  zoom.setPadding(0,host.dp(16),0,0);
  TextView level=host.text("",14);
  Runnable refresh=()->level.setText("Zoom  "+Math.round(reader.z*100)+"%");
  refresh.run();
  zoom.addView(level,new LayoutParams(0,-2,1));
  for(String name:new String[]{"\u2212","Fit","+"}){
   float factor=name.equals("Fit")?0:name.startsWith("+")?1.25f:.8f;
   Button b=control(name.trim(),()->{
    reader.step(factor==0?1/reader.z:factor);
    refresh.run();
   });
   b.setContentDescription(factor==0?"Fit width":factor>1?"Zoom in":"Zoom out");
   LayoutParams lp=new LayoutParams(host.dp(48),host.dp(48));
   lp.leftMargin=host.dp(4);
   zoom.addView(b,lp);
  }
  panel.addView(zoom);
  int[] layout=choices(panel,"Layout",new String[]{"Scroll","Single page"},single?1:0);
  int[] color=choices(panel,"Page color",new String[]{"Original","Light","Dark"},mode);
  TextView label=host.text("Ink width   "+weight+"%",14);
  label.setPadding(0,host.dp(16),0,0);
  panel.addView(label);
  SeekBar slider=new SeekBar(host);
  slider.setMax(60);
  slider.setProgress((weight-50)/5);
  slider.setThumbTintList(android.content.res.ColorStateList.valueOf(host.accent));
  slider.setProgressTintList(android.content.res.ColorStateList.valueOf(host.accent));
  slider.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener(){
   public void onProgressChanged(SeekBar s,int p,boolean user){label.setText("Ink width   "+(50+5*p)+"%");}
   public void onStartTrackingTouch(SeekBar s){}
   public void onStopTrackingTouch(SeekBar s){}
  });
  panel.addView(slider,new LayoutParams(-1,host.dp(48)));
  TextView hint=host.text("Layout, color and ink width are saved on this device only.",13);
  hint.setTextColor(host.muted);
  panel.addView(hint);
  Button classic=control("Use classic viewer",()->{dialog.dismiss();fallback.run();});
  host.buttonStyle(classic,host.paper,host.accent,12);
  panel.addView(classic);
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
    pager.setVisibility(single?VISIBLE:GONE);
    reader.go(page);
   }
   dialog.dismiss();
  });
  ScrollView scroll=new ScrollView(host);
  scroll.addView(panel);
  dialog=new AlertDialog.Builder(host).setView(scroll).show();
  Window window=dialog.getWindow();
  window.setBackgroundDrawable(new android.graphics.drawable.ColorDrawable(0));
  window.setLayout(Math.min(host.dp(460),getResources().getDisplayMetrics().widthPixels-host.dp(24)),-2);
 }
 void close(){
  toolbar.removeView(status);
  toolbar.removeView(menu);
  if(dialog!=null)dialog.dismiss();
  reader.generation++;reader.fling.forceFinished(true);
  reader.removeCallbacks(reader.settle);reader.pages.evictAll();
  executor.shutdownNow();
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
  Reader(){super(NativeReader.this.host);setBackgroundColor(host.paper);pinch.setQuickScaleEnabled(false);}
  void reset(float[] ratios){
   generation++;busy=false;pages.evictAll();failed.clear();fling.forceFinished(true);
   x=y=0;z=1;selectedPage=0;
   top=new float[ratios.length+1];
   for(int i=0;i<ratios.length;i++)top[i+1]=top[i]+ratios[i]+.016f;
   invalidate();
  }
  float width(){return getWidth()*z;}
  int currentPage(){return single?selectedPage:at(y+getHeight()/2f);}
  void jump(int delta){if(count>0)go(currentPage()+delta);}
  void go(int page){fling.forceFinished(true);selectedPage=Math.max(0,Math.min(count-1,page));move(0,single?0:top[selectedPage]*width());}
  int maxY(){if(single&&count>0)return Math.max(0,Math.round((top[selectedPage+1]-top[selectedPage]-.016f)*width())-getHeight());return Math.max(0,Math.round(top[top.length-1]*width())-getHeight());}
  int maxX(){return Math.round(width()-getWidth());}
  void move(float a,float b){
   x=Math.max(0,Math.min(maxX(),a));y=Math.max(0,Math.min(maxY(),b));invalidate();
  }
  void zoom(float factor,float a,float b){
   float old=z;z=Math.max(1,Math.min(5,z*factor));
   move((x+a)*z/old-a,(y+b)*z/old-b);
   settled=false;removeCallbacks(settle);postDelayed(settle,220);
  }
  void step(float factor){fling.forceFinished(true);zoom(factor,getWidth()/2f,getHeight()/2f);}
  final android.view.ScaleGestureDetector pinch=new android.view.ScaleGestureDetector(host,
   new android.view.ScaleGestureDetector.SimpleOnScaleGestureListener(){
    public boolean onScale(android.view.ScaleGestureDetector d){
     scaled=true;zoom(d.getScaleFactor(),d.getFocusX(),d.getFocusY());return true;
    }
   });
  final android.view.GestureDetector gestures=new android.view.GestureDetector(host,
   new android.view.GestureDetector.SimpleOnGestureListener(){
    public boolean onDown(android.view.MotionEvent e){fling.forceFinished(true);scaled=false;return true;}
    public boolean onDoubleTap(android.view.MotionEvent e){zoom(z>1?1/z:2,e.getX(),e.getY());return true;}
    public boolean onScroll(android.view.MotionEvent a,android.view.MotionEvent b,float dx,float dy){
     if(!pinch.isInProgress())move(x+dx,y+dy);return true;
    }
    public boolean onFling(android.view.MotionEvent a,android.view.MotionEvent b,float vx,float vy){
     if(!scaled){fling.fling((int)x,(int)y,(int)-vx,(int)-vy,0,maxX(),0,maxY());postInvalidateOnAnimation();}
     return true;
    }
   });
  public boolean onTouchEvent(android.view.MotionEvent e){
   pinch.onTouchEvent(e);gestures.onTouchEvent(e);return true;
  }
  public void computeScroll(){
   if(fling.computeScrollOffset()){move(fling.getCurrX(),fling.getCurrY());postInvalidateOnAnimation();}
  }
  protected void onSizeChanged(int w,int h,int old,int oh){
   fling.forceFinished(true);if(old>0)move(x*w/old,y*w/old);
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
   int ticket=generation,color=mode,inkWidth=weight;
   executor.execute(()->{
    Bitmap result=null;
    try{
     byte[] data=w<320?null:NativeReader.draw(i,w,color,inkWidth);
     if(data!=null){
      result=Bitmap.createBitmap(w,data.length/(4*w),Bitmap.Config.ARGB_8888);
      result.copyPixelsFromBuffer(ByteBuffer.wrap(data));
     }
    }catch(OutOfMemoryError error){result=null;}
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
   int center=currentPage();if(single)first=last=center;
   String title=(center+1)+" / "+count;
   if(!title.contentEquals(status.getText())){
    status.setText(title);
    status.setContentDescription("Page "+(center+1)+" of "+count+". Tap to fit width");
    previous.setEnabled(center>0);
    next.setEnabled(center<count-1);
    previous.setAlpha(center>0?1f:.4f);
    next.setAlpha(center<count-1?1f:.4f);
   }
   request(center,960);
   for(int i=first;i<=last;i++){
    request(i,960);
    float offset=single?top[i]:0;
    float a=(top[i]-offset)*w-y,b=(top[i+1]-offset-.016f)*w-y;
    Bitmap page=pages.get(i);
    if(page!=null)c.drawBitmap(page,null,new android.graphics.RectF(-x,a,w-x,b),paint);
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
