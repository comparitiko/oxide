export function landscape(c,dark=false){
 function panorama(){
 const p=c.getContext('2d'),w=c.clientWidth,h=c.clientHeight
 if(!w||!h)return
 c.width=w*2;c.height=h*2;p.scale(2,2)
 let seed=5629
 const rand=()=>((seed=seed*16807%2147483647)/2147483647)
 function line(a,b,x,y,color,width=1){p.strokeStyle=color;p.lineWidth=width;p.beginPath();p.moveTo(a,b);p.lineTo(x,y);p.stroke()}
 if(dark){
   for(let i=0;i<60;i++){
     p.fillStyle='rgba(255,230,200,'+(.35+rand()*.45)+')'
     p.beginPath();p.arc(rand()*w,rand()*h*.58,.35+rand()*.55,0,Math.PI*2);p.fill()
   }
   seed=5629
 }
 p.fillStyle=dark?'#f1cb9f':'#ed9957';p.beginPath();p.arc(w*.708,h*.45,h*.242,0,Math.PI*2);p.fill()
 for(let i=0;i<38;i++){let x=rand()*w,y=rand()*h*.56;line(x,y,x+rand()*58,y,dark?'#d8dcf416':'#fff7e57a',rand()*2)}
 function ridge(points,base,shade){
 let at=0,ys=[]
 for(let i=1;i<points.length;i++){
 const a=points[i-1],b=points[i]
 for(;at<b[0]*w;at++){
 const t=(at/w-a[0])/(b[0]-a[0])
 ys.push(h*(a[1]+(b[1]-a[1])*t)+Math.sin(at*.28)+Math.sin(at*.091)*1.6+rand()*1.9)
 }}
 p.fillStyle=base;p.beginPath();p.moveTo(0,h);ys.forEach((y,x)=>p.lineTo(x,y));p.lineTo(w,h);p.fill()
 p.save();p.clip()
 for(let x=0;x<w;x+=2){let y=ys[x],d=rand()*h*.37;line(x,y,x+d*.9,y+d,shade,rand()*1.65)}
 p.restore()
 return ys
 }
 ridge([[0,.8],[.34,.44],[.43,.58],[.54,.32],[.6,.53],[.64,.42],[.73,.62],[.78,.44],[.81,.46],[.887,.14],[.94,.39],[1,.31]],dark?'#72677a':'#e7ba8d',dark?'#514c648c':'#be794b7a')
 ridge([[0,.9],[.44,.78],[.55,.56],[.62,.65],[.67,.61],[.72,.69],[.85,.44],[.89,.51],[.97,.23],[1,.31]],dark?'#4b5065':'#cf8653',dark?'#30395080':'#9954348c')
 const ys=ridge([[0,1],[.55,.88],[.69,.75],[.79,.81],[.91,.54],[1,.46]],dark?'#2e3549':'#955332',dark?'#24273766':'#653c2d66')
 function pine(x,y,s,color){line(x,y,x,y-s,color,.9);for(let i=1;i<=16;i++){let t=s*i/18;for(let dir of [-1,1])line(x,y-s+t,x+dir*t*(.07+rand()*.16),y-s+t*1.22,color,1.3)}}
 for(let i=0;i<280;i++){let x=Math.floor(w*(.48+.52*rand()));pine(x,ys[x]+6,6+rand()*(x>w*.85?21:10),dark?'#2b3142':'#8f4e31')}
 for(let i=0;i<90;i++){let x=w*(.78+.22*rand());pine(x,h*1.05,rand()*(x/w-.78)*h*3.65+9,dark?'#171b29':'#58392d')}
 for(let i=0;i<3;i++){let x=w*.605+i*12,y=h*.23+(i%2)*5;line(x-4,y,x,y+2,dark?'#d7c5be':'#674533');line(x,y+2,x+4,y-1,dark?'#d7c5be':'#674533')}
 for(let i=0;i<w*h*.5;i++){p.fillStyle=rand()<.5?'#5e381b10':'#fffff91a';p.fillRect(rand()*w,rand()*h,.84,.84)}
}
 const observer=new ResizeObserver(panorama)
 observer.observe(c)
 return {update(value){if(value!==dark){dark=value;panorama()}},destroy:()=>observer.disconnect()}
}
