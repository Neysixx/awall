precision highp float;
uniform vec2 grid;uniform float t,fx,amt,still,n,detail,move,range;uniform vec3 tint;uniform sampler2D G,K;
float h(vec2 p){p=fract(p*vec2(.1031,.1030));p+=dot(p,p.yx+33.33);return fract((p.x+p.y)*p.x);}
float ns(vec2 p){vec2 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);
 return mix(mix(h(i),h(i+vec2(1,0)),f.x),mix(h(i+vec2(0,1)),h(i+vec2(1,1)),f.x),f.y);}
vec4 at(vec2 c){return texture2D(G,((still>.5?floor(c+.5):c)+.5)/grid);}
void main(){
 vec2 c=floor(gl_FragCoord.xy),u=c;
 float gain=1.,plus=0.,white=0.,split=0.,k=grid.x/200.;
 if(fx<.5){
  u+=amt*k*vec2(sin(c.y*.24/k+t*1.3)*2.4+sin(c.y*.08/k-t*.7)*2.4,sin(c.x*.05/k+t)*1.3);
  gain=1.+.45*amt*sin(c.x*.07/k+c.y*.16/k-t*2.);
 }else if(fx<1.5){
  vec2 q=c*vec2(1.,2.)/k;
  u+=amt*k*8.*vec2(ns(q*.045+vec2(t*.35,-t*.2))-.5,(ns(q*.045+vec2(40.-t*.25,t*.3))-.5)*.5);
  gain=1.+1.7*amt*(ns(q*.07-vec2(t*.5,t*.15))-.5);
 }else if(fx<2.5){
  float r=h(vec2(c.x,7.)),d=fract(t*(.08+.2*r)+r*9.-c.y/grid.y*(.5+.6*r)),q=(1.-d)*(1.-d);
  gain=mix(1.,.28+1.5*q,amt);plus=amt*.42*q*q*step(.35,h(vec2(c.x,3.)));
  plus+=amt*.16*q*(h(c+floor(t*5.))-.5);white=amt*smoothstep(.03,0.,d);
 }else if(fx<3.5){
  float o=h(c),e=t*(.5+o)+o*20.,r=h(c+floor(e)*3.7),s=sin(fract(e)*3.14159);
  float on=step(1.-.35*amt,r);gain=1.+on*s*.9-amt*.12;plus=on*s*.08;white=on*s*.35;
 }else if(fx<4.5){
  float s=fract((c.x+c.y*1.4)/(grid.x+grid.y*1.4)-t*.13),b=exp(-pow((s-.5)*8.,2.));
  gain=1.-.5*amt+b*1.3*amt;white=b*.3*amt;
 }else{
  float ti=floor(t*6.),b=floor(c.y/3.),r=h(vec2(b,ti));
  float on=step(1.-.22*amt,r)*step(.35,h(vec2(ti,2.)));
  u.x+=on*(h(vec2(b,ti+9.))-.5)*36.*k;split=amt*(1.+on*4.)*k;
  gain=1.+.2*amt*(h(vec2(c.y,ti))-.5);
 }
 if(move>.5){gl_FragColor=vec4((u-c)/range*.5+.5,0.,1.);return;}
 vec4 s=at(u);vec3 col=s.rgb;
 if(split>0.){col.r=at(u+vec2(split,0.)).r;col.b=at(u-vec2(split,0.)).b;}
 float L=clamp(s.a*gain+plus,0.,1.);
 if(detail>.5){ /* the image gives the color: only output how to light it */
  L=floor(L*255.+.5)/255.;
  float ink=texture2D(K,vec2((floor(L*(n-1.)+.5)+.5)/256.,.5)).r;
  gl_FragColor=vec4(.25/max(ink,.25),mix(1.,clamp(gain,.35,1.6),.7)*.5,clamp(white+plus*1.6,0.,1.),L);return;
 }
 col=mix(col,tint,clamp(plus*2.,0.,.8));col=col*mix(1.,clamp(gain,.35,1.6),.7);col=mix(col,vec3(1.),white);
 if(still>.5)L=s.a; /* pasted ASCII: its letters stay, only the colors move */
 gl_FragColor=vec4(col/1.5,L); /* col can reach 1.42 */
}
