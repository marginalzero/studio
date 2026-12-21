export type Point={x:number;y:number|null}
// Retain both extrema and a gap in each interval, in source order.
export function sample<T extends Point>(points:readonly T[]):readonly T[]{
 if(points.length<=2000)return points
 const selected=[points[0]]
 const stride=Math.ceil((points.length-2)/666)
 for(let start=1;start<points.length-1;start+=stride){
  let low=-1,high=-1,gap=-1
  for(let i=start;i<Math.min(points.length-1,start+stride);i++){
   const y=points[i].y
   if(y===null){gap=i;continue}
   if(low<0||y<points[low].y!)low=i
   if(high<0||y>points[high].y!)high=i
  }
  for(const i of [...new Set([low,high,gap])].sort((a,b)=>a-b))if(i>=0)selected.push(points[i])
 }
 selected.push(points[points.length-1])
 return selected
}
