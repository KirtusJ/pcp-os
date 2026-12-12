/* Fixed-response, two-channel simulated detector in PCP-OS. */
__asm__(".pushsection .rodata\n.balign 16\n.global events\nevents:\n.incbin \"modes.bin\"\n.popsection\n");
extern const int events[];
static unsigned int counts[1280*720][2];
static int clamp(int v){return v>255?255:v;}
static void camera(int i){
  int total=0,u=0;
  for(int j=0;j<12000;j++){
     int v=events[12000*i+j];
     if(!v)continue;
     int id=(v>0?v:-v)-1;
     if(id<78*1280||id>=658*1280)stop(8);
     total++;u+=v>0;
     int x=id%1280;
     for(int a=-4;a<=4;a++)for(int b=-4;b<=4;b++){
        if(x+b<0||x+b>=1280)continue;
        counts[id+a*1280+b][v<0]+=shape[a*a+b*b];
     }
  }
  emit("COUNTS ");num(i);emit(" ");num(total);emit(" ");num(u);emit("\n");
  for(int k=74*1280;k<662*1280;k++){
     I p=counts[k][0],m=counts[k][1];
     if(p+m==0)continue;
     counts[k][0]=counts[k][1]=0;
     I r=34*p+255*m,g=210*p+119*m,b=255*p+48*m;
     buf[k]=((5+250*r/(r+42500))<<16)|((10+245*g/(g+42500))<<8)|(18+237*b/(b+42500));
  }
}
void draw(void){
   start(1280,720);scale=1;
   I kb=sc(2,(I)"/dev/kbd",0x800,0,0,0,0);
   if(kb<0)stop(6);
   for(int i=0;i<=96;i++){
      fill(0,0,1280,720,0x050a12);
      camera(i);labels();stamp(i);
      flip(i,kb);
   }
   stop(0);
}
