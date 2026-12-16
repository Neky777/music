// Offline parametric Dock icon. No drawing loop is required at runtime.
#include <CoreGraphics/CoreGraphics.h>
#include <ImageIO/ImageIO.h>
#include <cmath>
#include <algorithm>
#include <vector>
#include <random>
using namespace std;
struct V{
 double x,y,z;
 V operator+(V b)const{return {x+b.x,y+b.y,z+b.z};}
 V operator-(V b)const{return {x-b.x,y-b.y,z-b.z};}
 V operator*(double b)const{return {x*b,y*b,z*b};}
 double dot(V b)const{return x*b.x+y*b.y+z*b.z;}
 V unit()const{return (*this)*(1/sqrt(max(1e-16,dot(*this))));}
 V cross(V b)const{return {y*b.z-z*b.y,z*b.x-x*b.z,x*b.y-y*b.x};}
};
V curve(double t){return {.60*cos(t+.28)+.095*cos(3*t),.55*sin(t-.12)+.14*sin(3*t+.8),.31*cos(t*2+.6)};}
V surface(double t,double a){
 V p=curve(t),z=(curve(t+.0001)-p).unit();
 V r=z.cross({0,0,1}).unit(),s=z.cross(r);
 double tilt=t*1.5+.35*sin(3*t)+.6;
 V u=r*cos(tilt)+s*sin(tilt),v=r*(-sin(tilt))+s*cos(tilt);
 double bulge=1+.19*cos(t*3+.6);
 return p+(u*(.46*cos(a))+v*(.19*sin(a)))*bulge;
}
double sat(double x){return clamp(x,0.,1.);}
V mix(V a,V b,double t){return a*(1-t)+b*t;}
int main(int argc,char**argv){
 const int W=1800;
 vector<double> depth(W*W,-4);
 vector<V> img(W*W,{15,15,17});
 for(int i=0;i<9000;i++){
  double t=i*(2*M_PI/9000);
  double ridge=.5+.5*cos(236*t);
  for(int j=0;j<3500;j++){
    double a=j*(2*M_PI/3500);
    V p=surface(t,a),n=(surface(t+.001,a)-p).cross(surface(t,a+.001)-p).unit();
    if(n.z<0)n=n*(-1);
    V dir=(curve(t+.0001)-curve(t)).unit();
    V normal=(n+dir*(.40*sin(236*t))).unit();
    double q=normal.dot({-.45,-.65,.59});
    double lum=.085+.78*pow(sat(.48+.54*q),1.7)+.18*pow(1-n.z,4);
    double band=pow(ridge,.35)*.67+.33;
    double spec=pow(sat(normal.dot({-.28,-.36,.89})),22);
    double rim=pow(sat(normal.dot({.75,.55,.35})),6);
    V coral=mix({221,33,4},{303,129,64},sat(q+.12));
    V purple=mix({71,34,184},{194,196,267},sat(q*.8+.28));
    double blend=sat(.32+.85*cos(t+.34)+.38*sin(a*2+2*t));
    V col=mix(purple,coral,blend);
    col=col*(lum*band*sat(.87+p.z*.35))+V{128,138,145}*spec+V{234,42,13}*(.75*rim)+V{9,6,12};
    int x=round((.458+.392*p.x)*W),y=round((.467+.392*p.y)*W);
    for(int dy=0;dy<=1;dy++)for(int dx=0;dx<=1;dx++){
     int r=(y+dy)*W+x+dx;if(x+dx<0||x+dx>=W||r<0||r>=W*W||depth[r]>=p.z)continue;
     depth[r]=p.z;img[r]=col;
    }
  }
 }
 mt19937 gen(642);
 normal_distribution<> noise(0,1);
 {
  const int size=1024;
  // Retain the original grain pattern of the printed mark.
  for(int n=0;n<size*size;n++)noise(gen);
  vector<unsigned char> buf(size*size*4);
  for(int y=0;y<size;y++)for(int x=0;x<size;x++){
   double u=(x+.5)/size-.5,v=(y+.5)/size-.5;
   double k=1.19;
   auto idx=[&](double s){return clamp(int((s*k+.5)*W),0,W-1);};
   int src=idx(v)*W+idx(u);
   V c=(img[src]+img[src-1+(src==0)]+img[min(src+W,W*W-1)])*(1./3.);
   double alpha=1;
   {double d=hypot(max(0.,abs(u)-.228),max(0.,abs(v)-.228));alpha=sat((.178-d)*size);c=c+V{46,45,41}*sat((d-.172)*180);}
   double grain=noise(gen)*(depth[src]>-4?4.6:0);
   int at=4*(y*size+x);for(double value:{c.x,c.y,c.z})buf[at++]=clamp((value+grain)*alpha,0.,255.);
   buf[at]=alpha*255;
  }
  auto ctx=CGBitmapContextCreate(buf.data(),size,size,8,4*size,CGColorSpaceCreateWithName(kCGColorSpaceSRGB),kCGImageAlphaPremultipliedLast);
  auto image=CGBitmapContextCreateImage(ctx);
  auto url=CFURLCreateWithFileSystemPath(NULL,CFSTR("assets/Icon.png"),kCFURLPOSIXPathStyle,false);
  auto out=CGImageDestinationCreateWithURL(url,CFSTR("public.png"),1,NULL);
  CGImageDestinationAddImage(out,image,NULL);CGImageDestinationFinalize(out);
 }
}
