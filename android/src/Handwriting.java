package local.snotes.companion;

import android.graphics.*;
import android.util.AtomicFile;
import java.io.*;
import java.util.ArrayList;
import org.json.*;

// Coordinates are fractions of page dimensions. Width is per thousand page widths.
final class Handwriting {
 static final class Line {
  final int page; final float width; int alpha=255; float left=1,top=1,right,bottom,cw,ch; Path cached; int rgb,offset=-1;
  final Path path=new Path();
  final ArrayList<float[]> points=new ArrayList<>();
  Line(int page,int rgb,float width){this.page=page;this.rgb=rgb;this.width=width;}
  void add(float x,float y){
   left=Math.min(left,x);top=Math.min(top,y);right=Math.max(right,x);bottom=Math.max(bottom,y);
   if(points.isEmpty())path.moveTo(x,y);
   else path.lineTo(x,y);
   points.add(new float[]{x,y});
  }
 }
 final ArrayList<Line> lines=new ArrayList<>();
 int saved;
 static File layer(File note){return new File(note.getPath()+".ink.json");}
 void load(File note,int pages) throws Exception {
  AtomicFile file=new AtomicFile(layer(note));
  if(!file.getBaseFile().exists()&&!new File(layer(note)+".bak").exists())return;
  JSONArray data=new JSONArray(new String(file.readFully(),"UTF-8"));
  for(int i=0;i<data.length();i++){
   JSONObject obj=data.getJSONObject(i);
   Line l=new Line(obj.getInt("page"),obj.getInt("rgb"),obj.getInt("width"));
   JSONArray pts=obj.getJSONArray("points");
   if(l.page<0||l.page>=pages||l.width<1||l.width>30||pts.length()==0)throw new IOException();
   for(int j=0;j<pts.length();j++){
    JSONArray p=pts.getJSONArray(j);
    float x=(float)p.getDouble(0),y=(float)p.getDouble(1);
    if(!(x>=0&&x<=1&&y>=0&&y<=1))throw new IOException();
    l.add(x,y);
   }
   lines.add(l);
  }
  saved=lines.size();
 }
 final java.util.Map<Integer,ArrayList<Line>> original=new java.util.HashMap<>();
 final java.util.Map<Integer,java.util.Map<Integer,Integer>> edits=new java.util.HashMap<>();
 final ArrayList<Line> selection=new ArrayList<>();
 Line loop;
 static final class Photo {
  boolean deleted;int page,offset=-1;RectF rect,initial;Bitmap bitmap;String png;
  Photo(int p,RectF r,Bitmap b,String data){page=p;rect=r;bitmap=b;png=data;}
 }
 final ArrayList<Photo> images=new ArrayList<>();
 void image(Photo photo){selectedPhoto=photo;images.add(photo);history.add(()->images.remove(photo));}
 boolean moving;
 private Photo dragged;
 private RectF before;
 private float startX,startY;
 boolean dragging(){return dragged!=null;}
 Photo selectedPhoto;
 private int handle=-1;
 private float pageWidth,pageHeight;
 void deletePhoto(){
  finishMove(true);
  Photo pic=selectedPhoto;selectedPhoto=null;
  if(pic!=null){pic.deleted=true;history.add(()->pic.deleted=false);}
 }
 void startMove(int page,float x,float y,float w,float h,float hit){
  finishMove(true);handle=-1;pageWidth=w;pageHeight=h;
  if(selectedPhoto!=null&&selectedPhoto.page==page){
   RectF r=selectedPhoto.rect;
   float nearest=hit*hit;
   for(int i=0;i<4;i++){
    float dx=(x-((i&1)==0?r.left:r.right))*w,dy=(y-(i<2?r.top:r.bottom))*h;
    if(dx*dx+dy*dy<=nearest){handle=i;nearest=dx*dx+dy*dy;}
   }
  }
  if(handle<0){
   selectedPhoto=null;
   for(int i=images.size()-1;i>=0;i--){
    Photo p=images.get(i);
    if(!p.deleted&&p.page==page&&p.rect.contains(x,y)){selectedPhoto=p;break;}
   }
  }
  if(selectedPhoto!=null){
   dragged=selectedPhoto;before=new RectF(dragged.rect);startX=x;startY=y;
  }
 }
 void moveTo(float x,float y){
  if(dragged==null)return;
  dragged.rect.set(before);
  if(handle>=0){
   boolean left=(handle&1)==0,top=handle<2;
   float ax=left?before.right:before.left,ay=top?before.bottom:before.top;
   float vx=(left?-1:1)*before.width(),vy=(top?-1:1)*before.height();
   float dx=vx*pageWidth,dy=vy*pageHeight,len2=dx*dx+dy*dy;
   if(len2<=0)return;
   float scale=1+((x-startX)*pageWidth*dx+(y-startY)*pageHeight*dy)/len2;
   float limit=Math.min((left?ax:1-ax)/Math.abs(vx),(top?ay:1-ay)/Math.abs(vy));
   scale=Math.min(limit,Math.max(Math.min(1,48f/(float)Math.sqrt(len2)),scale));
   float bx=Math.max(0,Math.min(1,ax+vx*scale)),by=Math.max(0,Math.min(1,ay+vy*scale));
   dragged.rect.set(Math.min(ax,bx),Math.min(ay,by),Math.max(ax,bx),Math.max(ay,by));
  }else{
   dragged.rect.offset(Math.max(-before.left,Math.min(1-before.right,x-startX)),
                       Math.max(-before.top,Math.min(1-before.bottom,y-startY)));
  }
 }
 boolean finishMove(boolean cancel){
  if(dragged==null)return false;
  Photo p=dragged;RectF old=before;dragged=null;
  if(cancel)p.rect.set(old);
  if(old.equals(p.rect))return false;
  history.add(()->p.rect.set(old));return true;
 }
 static ArrayList<Line> unpack(int page,byte[] data,ArrayList<Photo> photos){
  java.nio.ByteBuffer buf=java.nio.ByteBuffer.wrap(data).order(java.nio.ByteOrder.LITTLE_ENDIAN);
  ArrayList<Line> out=new ArrayList<>();
  while(buf.hasRemaining()){
   int off=buf.getInt(),rgb=buf.getInt();
   if(off==-1){
    RectF rect=new RectF(buf.getFloat(),buf.getFloat(),buf.getFloat(),buf.getFloat());
    int n=buf.getInt();
    if(n<1||n>buf.remaining())throw new IllegalArgumentException("Incomplete image");
    Bitmap bitmap=BitmapFactory.decodeByteArray(data,buf.position(),n);
    buf.position(buf.position()+n);
    if(bitmap==null)throw new IllegalArgumentException("Invalid image");
    Photo p=new Photo(page,rect,bitmap,null);p.offset=rgb;p.initial=new RectF(rect);photos.add(p);continue;
   }
   Line l=new Line(page,rgb&0xffffff,buf.getFloat());l.alpha=rgb>>>24;l.offset=off;
   int n=buf.getInt();
   for(int i=0;i<n;i++)l.add(buf.getFloat(),buf.getFloat());
   out.add(l);
  }
  return out;
 }
 void nativeChange(Line l,int rgb){
  java.util.Map<Integer,Integer> map=edits.computeIfAbsent(l.page,p->new java.util.HashMap<>());
  Integer previous=map.put(l.offset,rgb);
  removed.add(()->{if(previous==null)map.remove(l.offset);else map.put(l.offset,previous);});
 }
 boolean deleted(Line l){
  return l.offset>=0&&edits.containsKey(l.page)&&edits.get(l.page).getOrDefault(l.offset,0)==-1;
 }
 void select(){
  selection.clear();
  if(loop==null||loop.points.size()<3)return;
  loop.add(loop.points.get(0)[0],loop.points.get(0)[1]);
  ArrayList<Line> candidates=new ArrayList<>(lines.subList(saved,lines.size()));
  if(original.containsKey(loop.page))candidates.addAll(original.get(loop.page));
  for(Line l:candidates){
   if(l.page!=loop.page||deleted(l))continue;
   boolean all=true;
   for(float[] p:l.points){
    boolean inside=false;
    for(int i=1;i<loop.points.size();i++){
     float[] a=loop.points.get(i-1),b=loop.points.get(i);
     if((a[1]>p[1])!=(b[1]>p[1])&&p[0]<(b[0]-a[0])*(p[1]-a[1])/(b[1]-a[1])+a[0])inside=!inside;
    }
    if(!inside){all=false;break;}
   }
   if(all)selection.add(l);
  }
 }
 void apply(int rgb){
  for(Line l:selection){
   if(l.offset>=0)nativeChange(l,rgb);
   else if(rgb<0){int idx=lines.indexOf(l);lines.remove(idx);removed.add(()->lines.add(idx,l));}
   else {int old=l.rgb;l.rgb=rgb;removed.add(()->l.rgb=old);}
  }
  finishErase(false);selection.clear();loop=null;
 }

 private final ArrayList<Runnable> history=new ArrayList<>();
 private final ArrayList<Runnable> removed=new ArrayList<>();
 void discard(){finishMove(true);selectedPhoto=null;moving=false;original.clear();edits.clear();images.clear();loop=null;selection.clear();lines.subList(saved,lines.size()).clear();history.clear();removed.clear();}
 void undo(){if(!history.isEmpty())history.remove(history.size()-1).run();}
 void add(Line line){lines.add(line);history.add(()->lines.remove(line));}
 boolean finishErase(boolean cancelled){
  if(removed.isEmpty())return false;
  ArrayList<Runnable> batch=new ArrayList<>(removed);
  removed.clear();
  Runnable restore=()->{for(int i=batch.size()-1;i>=0;i--)batch.get(i).run();};
  if(cancelled)restore.run();else history.add(restore);return !cancelled;
 }
 private static float distance(float x,float y,float ax,float ay,float bx,float by){
  float dx=bx-ax,dy=by-ay;
  float t=Math.max(0,Math.min(1,((x-ax)*dx+(y-ay)*dy)/Math.max(0.000001f,dx*dx+dy*dy)));
  float u=x-ax-t*dx,v=y-ay-t*dy;
  return u*u+v*v;
 }
 private static boolean hit(float ax,float ay,float bx,float by,float cx,float cy,float dx,float dy,float r){
  float ux=bx-ax,uy=by-ay,vx=dx-cx,vy=dy-cy;
  if((ux*(cy-ay)-uy*(cx-ax))*(ux*(dy-ay)-uy*(dx-ax))<0 &&
     (vx*(ay-cy)-vy*(ax-cx))*(vx*(by-cy)-vy*(bx-cx))<0)return true;
  float rr=r*r;
  return distance(ax,ay,cx,cy,dx,dy)<=rr||distance(bx,by,cx,cy,dx,dy)<=rr||
         distance(cx,cy,ax,ay,bx,by)<=rr||distance(dx,dy,ax,ay,bx,by)<=rr;
 }
 void erase(int page,float ax,float ay,float bx,float by,float w,float h,float radius,int weight){
  ArrayList<Line> nativeLines=original.get(page);
  int n=nativeLines==null?0:nativeLines.size();
  for(int i=lines.size()+n-1;i>=saved;i--){
   Line line=i>=lines.size()?nativeLines.get(i-lines.size()):lines.get(i);
   float pad=radius+line.width*w*weight/200000f;
   if(line.page!=page||line.left*w>Math.max(ax,bx)+pad||line.right*w<Math.min(ax,bx)-pad||
      line.top*h>Math.max(ay,by)+pad||line.bottom*h<Math.min(ay,by)-pad||deleted(line))continue;
   float cx=line.points.get(0)[0]*w,cy=line.points.get(0)[1]*h;
   for(float[] p:line.points){
    float dx=p[0]*w,dy=p[1]*h;
    if(hit(ax,ay,bx,by,cx,cy,dx,dy,radius+line.width*w*weight/200000f)){
     if(line.offset>=0){nativeChange(line,-1);break;}
     final int index=i;
     lines.remove(i);removed.add(()->lines.add(index,line));break;
    }
    cx=dx;cy=dy;
   }
  }
 }
 String encode(int percent) throws Exception {
  JSONArray data=new JSONArray();
  for(Line l:lines){
   JSONArray pts=new JSONArray();
   for(float[] p:l.points)pts.put(new JSONArray().put(p[0]).put(p[1]));
   data.put(new JSONObject().put("page",l.page).put("rgb",l.rgb).put("width",l.width).put("points",pts));
  }
  JSONArray changes=new JSONArray(),pics=new JSONArray();
  for(int page:edits.keySet())for(int off:edits.get(page).keySet())
   changes.put(new JSONArray().put(page).put(off).put(edits.get(page).get(off)));
  JSONArray moves=new JSONArray();
  for(Photo p:images){
   if(p.deleted){
    if(p.offset>=0)moves.put(new JSONArray().put(p.page).put(p.offset).put(JSONObject.NULL));
    continue;
   }
   JSONArray rect=new JSONArray().put(p.rect.left).put(p.rect.top).put(p.rect.right).put(p.rect.bottom);
   if(p.offset<0)pics.put(new JSONObject().put("page",p.page).put("png",p.png).put("rect",rect));
   else if(!p.rect.equals(p.initial))moves.put(new JSONArray().put(p.page).put(p.offset).put(rect));
  }
  return new JSONObject().put("percent",percent).put("lines",data).put("changes",changes).put("images",pics).put("moves",moves).toString();
 }
 private final Paint paint=new Paint(Paint.ANTI_ALIAS_FLAG);
 private final Matrix matrix=new Matrix();
 private final Path scaled=new Path();
 private final Path contour=new Path();
 private final Paint knob=new Paint(Paint.ANTI_ALIAS_FLAG);
 private final Paint edge=new Paint(Paint.ANTI_ALIAS_FLAG);
 private final Paint expand=new Paint(Paint.ANTI_ALIAS_FLAG);
 private float spacing;
 private void border(Canvas canvas,Path path,float unit){
  if(unit!=spacing){
   spacing=unit;
   edge.setStyle(Paint.Style.STROKE);
   edge.setStrokeJoin(Paint.Join.ROUND);
   edge.setPathEffect(new DashPathEffect(new float[]{5*unit,3.5f*unit},0));
  }
  edge.setStrokeWidth(2.6f*unit);edge.setColor(0xebffffff);canvas.drawPath(path,edge);
  edge.setStrokeWidth(1.4f*unit);edge.setColor(0xff2067e6);canvas.drawPath(path,edge);
 }
 void draw(Canvas c,int page,float x,float y,float w,float h,int weight,int mode){
  if(!original.containsKey(page)&&lines.isEmpty()&&images.isEmpty()&&loop==null)return;
  c.save();c.translate(x,y);c.clipRect(0,0,w,h);
  matrix.setScale(w,h);
  paint.setStrokeCap(Paint.Cap.ROUND);paint.setStrokeJoin(Paint.Join.ROUND);
  paint.setStyle(Paint.Style.STROKE);
  ArrayList<Line> savedLines=original.get(page);
  java.util.Map<Integer,Integer> colors=edits.get(page);
  if(savedLines!=null)for(Line l:savedLines){
   int rgb=colors==null?l.rgb:colors.getOrDefault(l.offset,l.rgb);
   if(rgb<0)continue;
   if(mode==1&&rgb==0xffffff)rgb=0;else if(mode==2&&rgb==0)rgb=0xffffff;
   paint.setColor(l.alpha<<24|rgb);paint.setStrokeWidth(l.width*w*weight/100000f);
   if(l.points.size()==1){float[] p=l.points.get(0);c.drawPoint(p[0]*w,p[1]*h,paint);}
   else{
    if(l.cached==null)l.cached=new Path();
    if(l.cw!=w||l.ch!=h){l.path.transform(matrix,l.cached);l.cw=w;l.ch=h;}
    c.drawPath(l.cached,paint);
   }
  }
  for(Photo pic:images)if(!pic.deleted&&pic.page==page)c.drawBitmap(pic.bitmap,null,new RectF(pic.rect.left*w,pic.rect.top*h,pic.rect.right*w,pic.rect.bottom*h),null);
  for(Line l:lines)if(l.page==page){
   paint.setColor(0xff000000|l.rgb);paint.setStrokeWidth(l.width*w*weight/100000f);
   if(l.points.size()==1){float[] p=l.points.get(0);c.drawPoint(p[0]*w,p[1]*h,paint);}
   else {l.path.transform(matrix,scaled);c.drawPath(scaled,paint);}
  }
  if(moving)for(Photo pic:images)if(!pic.deleted&&pic.page==page){
   contour.rewind();contour.addRect(pic.rect.left*w,pic.rect.top*h,pic.rect.right*w,pic.rect.bottom*h,Path.Direction.CW);
   float unit=Math.max(1,c.getDensity()/160f);
   border(c,contour,unit);
   if(pic==selectedPhoto)for(int i=0;i<4;i++){
    float px=((i&1)==0?pic.rect.left:pic.rect.right)*w;
    float py=(i<2?pic.rect.top:pic.rect.bottom)*h;
    knob.setColor(Color.WHITE);c.drawCircle(px,py,7*unit,knob);
    knob.setColor(0xff2067e6);c.drawCircle(px,py,5*unit,knob);
   }
  }
  if(loop!=null&&loop.page==page){
   float unit=Math.max(1,c.getDensity()/160f);
   loop.path.transform(matrix,scaled);border(c,scaled,unit);
   expand.setStyle(Paint.Style.STROKE);
   expand.setStrokeCap(Paint.Cap.ROUND);expand.setStrokeJoin(Paint.Join.ROUND);
   for(Line l:selection){
    float size=l.width*w*weight/100000f+5*unit;
    contour.rewind();
    if(l.left==l.right&&l.top==l.bottom){
     contour.addCircle(l.left*w,l.top*h,size/2,Path.Direction.CW);
    }else{
     l.path.transform(matrix,scaled);
     expand.setStrokeWidth(size);
     expand.getFillPath(scaled,contour);
    }
    border(c,contour,unit);
   }
  }
  c.restore();
 }
}
