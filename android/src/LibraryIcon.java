package local.snotes.companion;

import android.graphics.*;
import android.graphics.drawable.Drawable;

/** Shared line icons for the library and reader toolbars. */
final class LibraryIcon extends Drawable {
    enum Shape { GRID, LIST, MENU, SEARCH, MORE, BACK, FOLDER, NOTES, ADD, PEN, RUBBER, LASSO, PHOTO, UNDO, CHECK, WIDTH, COLOR, TRASH, PAN, MOVE_PHOTO }
    private final Shape shape;
    private final Paint pen = new Paint(Paint.ANTI_ALIAS_FLAG);

    LibraryIcon(Shape shape, int color) {
        this.shape = shape;
        pen.setColor(color);
        pen.setStyle(Paint.Style.STROKE);
        pen.setStrokeWidth(1.8f);
        pen.setStrokeCap(Paint.Cap.ROUND);
        pen.setStrokeJoin(Paint.Join.ROUND);
    }

    LibraryIcon width(float value){pen.setStrokeWidth(value);return this;}
    private void line(Canvas canvas, float... points) {
        Path path = new Path();
        path.moveTo(points[0], points[1]);
        for (int i = 2; i < points.length; i += 2) path.lineTo(points[i], points[i+1]);
        canvas.drawPath(path, pen);
    }

    @Override public void draw(Canvas canvas) {
        Rect box = getBounds();
        canvas.save();
        canvas.translate(box.left, box.top);
        canvas.scale(box.width()/24f, box.height()/24f);
        switch (shape) {
            case PAN:line(canvas,12,2,12,22);line(canvas,2,12,22,12);line(canvas,9,5,12,2,15,5);line(canvas,9,19,12,22,15,19);line(canvas,5,9,2,12,5,15);line(canvas,19,9,22,12,19,15);break;
            case PEN:
                canvas.save();canvas.rotate(38,12,12);
                pen.setStyle(Paint.Style.FILL);int tint=pen.getColor();
                pen.setColor(0xff62728c);canvas.drawRoundRect(8,1,16,17,2,2,pen);
                pen.setColor(0xff39465a);canvas.drawRoundRect(12,1,16,17,2,2,pen);
                pen.setColor(tint);canvas.drawRect(8,4,16,7,pen);
                pen.setColor(0xffafbfd6);line(canvas,8,16,16,16,12,23,8,16);
                pen.setColor(tint);line(canvas,10,19,14,19,12,23,10,19);
                canvas.restore();pen.setStyle(Paint.Style.STROKE);break;
            case RUBBER:
                canvas.save();canvas.rotate(40,12,12);
                int old=pen.getColor();pen.setStyle(Paint.Style.FILL);
                pen.setColor(0xffee91aa);canvas.drawRoundRect(6,2,18,22,3,3,pen);
                pen.setColor(0xff687998);canvas.drawRect(6,8,18,16,pen);
                pen.setColor(0xffc7d2e4);canvas.drawRect(7,9,9,15,pen);
                pen.setColor(old);pen.setStyle(Paint.Style.STROKE);canvas.restore();break;
            case LASSO:
                pen.setPathEffect(new DashPathEffect(new float[]{3,2},0));
                canvas.drawOval(2,4,22,17,pen);pen.setPathEffect(null);
                Path rope=new Path();rope.moveTo(5,22);rope.cubicTo(19,14,5,10,6,16);canvas.drawPath(rope,pen);break;
            case MOVE_PHOTO:line(canvas,3,6,3,3,6,3);line(canvas,18,3,21,3,21,6);line(canvas,3,18,3,21,6,21);line(canvas,18,21,21,21,21,18);line(canvas,5,12,19,12);line(canvas,8,9,5,12,8,15);line(canvas,16,9,19,12,16,15);break;
            case PHOTO:
                canvas.drawRoundRect(2,4,22,20,3,3,pen);line(canvas,3,16,9,10,18,20);line(canvas,14,15,18,11,22,15);
                canvas.drawCircle(16,8,1,pen);break;
            case CHECK:line(canvas,3,12,10,19,21,5);break;
            case UNDO:line(canvas,8,5,3,10,8,15);line(canvas,3,10,15,10);canvas.drawArc(10,10,20,20,-90,180,false,pen);break;
            case WIDTH:
                Path wave=new Path();wave.moveTo(2,17);wave.cubicTo(10,-3,11,27,22,6);canvas.drawPath(wave,pen);break;
            case COLOR:pen.setStyle(Paint.Style.FILL);canvas.drawCircle(12,12,9,pen);pen.setStyle(Paint.Style.STROKE);break;
            case TRASH:line(canvas,4,6,20,6);line(canvas,6,7,7,21,17,21,18,7);line(canvas,9,3,15,3);break;
            case GRID:
                for(int y=4;y<=14;y+=10)for(int x=4;x<=14;x+=10)
                    canvas.drawRoundRect(x,y,x+6,y+6,1,1,pen);
                break;
            case LIST:
                for(int y=5;y<=19;y+=7){line(canvas,4,y,6,y);line(canvas,10,y,20,y);}
                break;
            case MENU:
                for (int y = 6; y <= 18; y += 6) line(canvas, 3,y,21,y);
                break;
            case SEARCH:
                canvas.drawCircle(10,10,6.5f,pen); line(canvas,15,15,21,21); break;
            case MORE:
                for (int y = 5; y <= 19; y += 7) canvas.drawCircle(12,y,.85f,pen);
                break;
            case BACK: line(canvas,15,4,7,12,15,20); break;
            case FOLDER: line(canvas,3,7,3,5,9,5,12,8,21,8,21,19,3,19,3,7); break;
            case NOTES:
                canvas.drawRoundRect(5,3,19,21,2,2,pen);
                line(canvas,8,9,16,9); line(canvas,8,13,14,13); break;
            case ADD: line(canvas,12,4,12,20); line(canvas,4,12,20,12); break;
        }
        canvas.restore();
    }
    @Override public void setAlpha(int alpha) { pen.setAlpha(alpha); invalidateSelf(); }
    @Override public void setColorFilter(ColorFilter filter) { pen.setColorFilter(filter); invalidateSelf(); }
    @Override public int getOpacity() { return PixelFormat.TRANSLUCENT; }
}
