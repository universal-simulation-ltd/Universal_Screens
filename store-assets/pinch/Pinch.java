import android.view.*; import android.os.SystemClock;
public class Pinch { public static void main(String[] a) throws Exception {
  int cy=Integer.parseInt(a[0]), r0=Integer.parseInt(a[1]), r1=Integer.parseInt(a[2]);
  Class<?> c=Class.forName("android.hardware.input.InputManagerGlobal"); Object im=c.getMethod("getInstance").invoke(null);
  java.lang.reflect.Method m=c.getMethod("injectInputEvent", InputEvent.class, int.class);
  long d=SystemClock.uptimeMillis(); int n=20;
  for(int i=-2;i<=n+2;i++){ float r=r0+(r1-r0)*Math.max(0,Math.min(n,i))/(float)n; int cnt=(i==-2||i==n+2)?1:2;
    int act=i==-2?0:i==n+2?1:i==-1?(5|(1<<8)):i==n+1?(6|(1<<8)):2;
    MotionEvent.PointerProperties[] p=new MotionEvent.PointerProperties[cnt]; MotionEvent.PointerCoords[] q=new MotionEvent.PointerCoords[cnt];
    for(int k=0;k<cnt;k++){p[k]=new MotionEvent.PointerProperties();p[k].id=k;p[k].toolType=1;q[k]=new MotionEvent.PointerCoords();q[k].x=540;q[k].y=k==0?cy-r:cy+r;q[k].pressure=1;q[k].size=1;}
    MotionEvent e=MotionEvent.obtain(d,SystemClock.uptimeMillis(),act,cnt,p,q,0,0,1,1,0,0,InputDevice.SOURCE_TOUCHSCREEN,0);
    m.invoke(im,e,0); Thread.sleep(16);} } }
