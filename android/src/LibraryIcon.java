package local.snotes.companion;

import android.graphics.*;
import android.graphics.drawable.Drawable;

/** Shared line icons for the library and reader toolbars. */
final class LibraryIcon extends Drawable {
    enum Shape { MENU, SEARCH, MORE, BACK, FOLDER, NOTES, ADD }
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
