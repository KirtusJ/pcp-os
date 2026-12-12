/* Back end for the plot compiler. Coordinates use a 1920 by 1080 logical canvas. */
static int ox,oy,scale;
static void bar(int x,int y,int w,int h,Pixel c){
 fill(x*scale-ox,y*scale-oy,w*scale,h*scale,c);
}
static void px(int x,int y,Pixel ink,int a){
 if((Pixel)x>=width||(Pixel)y>=height||!a)return;
 Pixel* p=buf+y*width+x;
 if(a>=255){*p=ink;return;}
 Pixel q=*p;
 Pixel rb=(((ink&0xff00ff)*a+(q&0xff00ff)*(256-a))>>8)&0xff00ff;
 *p=rb|((((ink&0xff00)*a+(q&0xff00)*(256-a))>>8)&0xff00);
}
static void label(int x,int y,int w,int h,Pixel c,const unsigned char *v){
 x=x*scale-ox;y=y*scale-oy;int k=2/scale;
 if(x>=width||y>=height||x+w/k<0||y+h/k<0)return;
 for(int j=0;j<h;j+=k)for(int i=0;i<w;i+=k){
   const unsigned char *p=v+j*w+i;
   int a=k==2?(p[0]+p[1]+p[w]+p[w+1]+2)/4:p[0];
   px(x+i/k,y+j/k,c,a);
 }
}
static void disc(int x,int y,int r,Pixel c){
 for(int j=-r;j<=r;j++)for(int i=-r;i<=r;i++){
   int q=r*r-i*i-j*j;
   if(q>=-r)px(x+i,y+j,c,q>=r?255:(r+q)*255/(2*r));
 }
}
static void stroke(int x,int y,int a,int b,int r,Pixel c){
 int dx=a-x,dy=b-y;
 int n=dx>0?dx:-dx;int d=dy>0?dy:-dy;if(d>n)n=d;if(n==0)n=1;
 for(int i=0;i<=n;i++)disc(x+i*dx/n,y+i*dy/n,r,c);
}
#define FP 1000000000L
typedef struct { I c,s,re,im; } Wave;
static I rnd(I a){return (a+(a<0?-FP/2:FP/2))/FP;}
static I series[8][2401];
static void simulate(int id,int steps,const Wave *initial,int n){
 if(id<0||id>=8||steps>2400||n>32)stop(5);
 Wave terms[32];
 for(int j=0;j<n;j++)terms[j]=initial[j];
 for(int i=0;i<=steps;i++){
   I sum=0;
   for(int j=0;j<n;j++){
     Wave *a=terms+j;
     sum+=a->re;
     I t=rnd(a->re*a->c-a->im*a->s);
     a->im=rnd(a->re*a->s+a->im*a->c);a->re=t;
   }
   series[id][i]=sum;
 }
}
static void lineplot(int id,int steps,int x,int w,int y,int h,int r,Pixel c){
 int a=0,b=0;
 for(int i=0;i<=steps;i++){
   int xx=x*scale-ox+(i*w*scale+steps/2)/steps;
   int yy=y*scale-oy-rnd(series[id][i]*h*scale);
   if(i)stroke(a,b,xx,yy,r*scale,c);
   a=xx;b=yy;
 }
}
static void point(int id,int i,int x,int y,int h,int r,Pixel c){
 disc(x*scale-ox,y*scale-oy-rnd(series[id][i]*h*scale),r*scale,c);
}
static void dump(int n,int steps){
 for(int i=0;i<=steps;i++){
   emit("DATA ");num(i);
   for(int j=0;j<n;j++){emit(" ");num(series[j][i]);}
   emit("\n");
 }
}
