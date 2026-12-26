precision highp float;
uniform vec2 res,grid,cell,off;uniform float n,glow,still,detail,range,split;uniform vec3 bg,tint;uniform sampler2D C,A,F,M;
void main(){
 vec2 p=(vec2(gl_FragCoord.x,res.y-gl_FragCoord.y)-off)/cell,c=floor(p);
 vec4 s=texture2D(C,(c+.5)/grid);vec3 col=s.rgb*1.5;
 float g=floor(s.a*(n-1.)+.5);
 vec2 a=(vec2(mod(g,16.),floor(g/16.))+clamp(p-c,.01,.99))/16.;
 float ink=texture2D(A,a).r;
 if(detail>.5){
  vec2 q=(p+(texture2D(M,p/grid).rg*2.-1.)*range)/grid,d=vec2(split/grid.x,0.);
  vec3 f=texture2D(F,q).rgb;
  if(split>0.){f.r=texture2D(F,q+d).r;f.b=texture2D(F,q-d).b;}
  vec3 lit=f*s.g*8.*s.r;lit/=max(1.,max(lit.r,max(lit.g,lit.b))); /* keeps the hue */
  gl_FragColor=vec4(mix(bg+f*glow*min(s.g*2.,1.),mix(lit,mix(tint,vec3(1.),.5),s.b),ink),1.);return;
 }
 gl_FragColor=vec4(mix(bg+col*s.a*glow*(still>.5?.12:.55),col,ink),1.);
}
