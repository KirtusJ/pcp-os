/* Integer Hermite synthesis for a state of known even joint parity.
   Input is spectral amplitudes, never rendered frames. */
typedef struct {int r,i;} Z;
#define N 256
#define NX 68
#define NY 48
__asm__(".pushsection .rodata\n.balign 16\n.global fields\nfields:\n.incbin \"modes.bin\"\n.popsection\n");
extern const int fields[];
static Z mid[NX][N],wave[N*N];
static I R(I z){return (z+131072)>>18;}
static I sq(I x){return x*x;}
static I mass(Z a){return sq(a.r)+sq(a.i);}
static void synth(const Z *C){
  const int *B=fields;
  for(int i=0;i<NX;i++)for(int k=0;k<N;k++){
    I re=0,im=0;
    for(int j=0;j<NY;j++){I y=B[k*NX+j];re+=y*C[i*NY+j].r;im+=y*C[i*NY+j].i;}
    mid[i][k]=(Z){R(re),R(im)};
  }
  for(int k=0;k<N;k++)for(int x=0;x<N;x++){
    I re=0,im=0;
    for(int i=0;i<NX;i++){I b=B[x*NX+i];re+=b*mid[i][k].r;im+=b*mid[i][k].i;}
    wave[(N-1-k)*N+x]=(Z){R(re),R(im)};
  }
}
/* Intensity is linear in sqrt(pi times probability density), capped at 1.
   Index 0 amber, 128 almost white, 256 turquoise. */
static Pixel color(I intensity,I balance){
  if(balance<0)balance=0;if(balance>256)balance=256;
  Pixel a=palette[balance],out=0;
  for(int j=0;j<=16;j+=8){
    I base=(0x09111d>>j)&255,ink=(a>>j)&255;
    out|=(base+((ink-base)*intensity+127)/255)<<j;
  }
  return out;
}
static void tile(int x,int y,Pixel c){
 Pixel *p=buf+y*width+x;
 p[0]=p[1]=p[width]=p[width+1]=c;
}
static I ab(I x){return x<0?-x:x;}
static void paint_state(int frame){
 I total=0,dx=0,dz=0,avg=0;
 for(int k=0;k<N*N;k++){
    Z a=wave[k],b=wave[N*N-1-k];
    I u=mass(a),v=mass(b),s=u+v,z=2*((I)a.r*b.r+(I)a.i*b.i);
    total+=s;dx+=ab(u-v);dz+=ab(z);avg+=z;
    if(!s)continue;
    I index=(s+1073741824)>>31;
    if(index>32767)index=32767;
    I intensity=light[index];
    if(!intensity)continue;
    int x=(k%N)*2,y=132+(k/N)*2;
    tile(65+x,y,color(intensity,(256*u+s/2)/s));
    tile(703+x,y,color(intensity,128+(128*z)/s));
 }
 emit("MASS ");num(frame);emit(" ");num(total);emit(" ");num(dx);
 emit(" ");num(dz);emit(" ");num(avg);emit("\n");
}
static void flip(int k,I kb){
  unsigned int hash=0;
  for(int i=0;i<1280*720;i++)hash+=(i+1U)*(buf[i]&0xffffff);
  if(sc(16,fd,0x5003,back,0,0,0))stop(4);
  emit("IMAGE ");num(k);emit(" ");num(hash);emit("\n");
  back=1-back;buf=base+back*width*height;
  I t=us();
  for(;;){
    unsigned char e[2];
    if(sc(0,kb,(I)e,2,0,0,0)==2 && !(e[1]&1))break;
    if(us()-t>25000000)stop(7);
    for(int i=0;i<600;i++)__asm__ volatile("pause");
  }
}
void draw(void){
  start(1280,720);scale=1;
  I kb=sc(2,(I)"/dev/kbd",0x800,0,0,0,0);
  if(kb<0)stop(6);
  const Z *all=(const Z*)(fields+N*NX);
  for(int k=0;k<FRAMES;k++){
     int frame=which[k];
     synth(all+k*NX*NY);
     fill(0,0,1280,720,0x09111d);
     labels();tick(frame);
     paint_state(frame);
     flip(frame,kb);
  }
  stop(0);
}
