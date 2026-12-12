/* Freestanding target for the Python plot compiler. The framebuffer API is
   the native PCP OS fb0 ABI used by Heliograph. Integer arithmetic only. */
typedef unsigned int Pixel;
typedef long I;
static I sc(I n,I a,I b,I c,I d,I e,I f) {
  register I r10 __asm__("r10")=d,r8 __asm__("r8")=e,r9 __asm__("r9")=f;
  I result;
  __asm__ volatile("syscall":"=a"(result):"a"(n),"D"(a),"S"(b),"d"(c),
    "r"(r10),"r"(r8),"r"(r9):"rcx","r11","memory");return result;
}
static void emit(const char *s) {
  I n=0;while(s[n])n++;
  while(n){I k=sc(1,1,(I)s,n,0,0,0);if(k<=0)return;n-=k;s+=k;}
}
static void num(I n) {
  char b[24];int i=23;b[i]=0;
  if(n<0){emit("-");n=-n;}
  do{b[--i]=48+n%10;n/=10;}while(n);
  emit(b+i);
}
static void stop(I code){sc(60,code,0,0,0,0,0);for(;;){}}
static I us(void){I t[2];sc(228,1,(I)t,0,0,0,0);return t[0]*1000000+t[1]/1000;}
static Pixel *base,*buf,info[6];static I fd,back,width,height;
static void start(int w,int h){
  fd=sc(2,(I)"/dev/fb0",2,0,0,0,0);
  info[0]=w;info[1]=h;
  I status=sc(16,fd,0x5002,(I)info,0,0,0);
  emit("MODE ");num(status);for(int i=0;i<6;i++){emit(" ");num(info[i]);}emit("\n");
  if(fd<0||status||info[0]!=w||info[1]!=h||info[2]!=4*w||info[3]!=2||info[4]>1)stop(2);
  I mem=sc(9,0,8L*w*h,3,1,fd,0);if(mem<0)stop(3);
  base=(Pixel*)mem;width=w;height=h;back=1-info[4];buf=base+back*w*h;
}
static void fill(int x,int y,int w,int h,Pixel c){
  for(int j=y;j<y+h;j++)if((Pixel)j<height)
    for(int i=x;i<x+w;i++)if((Pixel)i<width)buf[j*width+i]=c;
}
static void show(I id){
  if(sc(16,fd,0x5003,back,0,0,0))stop(4);
  emit("PRESENT ");num(id);emit("\n");
  back=1-back;buf=base+back*width*height;
  I t=us();while(us()-t<1800000)sc(24,0,0,0,0,0,0);
}
__asm__(".global _start\n_start:\n andq $-16,%rsp\n call draw\n ud2\n");
