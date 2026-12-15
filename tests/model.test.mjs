import {test} from 'node:test';
import assert from 'node:assert/strict';
import D from '../web/model.js';

test('日期与闰年', () => {
  assert.equal(D.validDate('2024-02-29'),true);
  for (const value of ['2025-02-29','2024-02-31','2026-13-01',null,'',12])
    assert.equal(D.validDate(value),false);
  assert.equal(D.shift('2024-02-28',1),'2024-02-29');
  assert.equal(D.shift('2026-03-08',1),'2026-03-09');
  assert.equal(D.shift('2026-11-01',-1),'2026-10-31');
  assert.equal(D.shift('2026-01-01',-1),'2025-12-31');
  assert.equal(D.nextMonth('2026-12-31',1),'2027-01-01');
});
test('月历从周一开始，覆盖所选月份，跨年日连续', () => {
  for(let y=2024;y<=2031;y++)for(let m=1;m<=12;m++){
    const start=y+'-'+D.pad(m)+'-01', dates=D.calendar(start);
    assert.equal(D.asDate(dates[0]).getDay(),1);
    assert.equal(D.asDate(dates.at(-1)).getDay(),0);
    assert.ok(dates.includes(start));
    assert.ok(dates.includes(D.shift(D.nextMonth(start,1),-1)));
    assert.ok([35,42].includes(dates.length));
    dates.forEach((d,i)=>assert.equal(d,D.shift(dates[0],i)));
  }
});
test('示例日程的完成率、勾选与零条任务',()=>{
  const day='2026-12-15';
  const tasks=D.demo(day).tasks.filter(t=>t.date===day);
  assert.deepEqual(D.stats(tasks),{total:7,done:3,left:4,percent:43});
  tasks.forEach(t=>t.done=true);
  assert.equal(D.stats(tasks).percent,100);
  assert.deepEqual(D.stats([]),{total:0,done:0,left:0,percent:0});
});
test('时间、重要优先与创建顺序互不影响',()=>{
  const a={time:'',done:false,important:true},b={time:'09:00',done:false,important:false};
  const c={time:'07:00',done:true,important:true}, tasks=[c,b,a];
  assert.deepEqual(D.order(tasks,'time'),[b,a,c]);
  assert.deepEqual(D.order(tasks,'priority'),[a,b,c]);
  assert.deepEqual(D.order(tasks,'created'),[b,a,c]);
  assert.deepEqual(tasks,[c,b,a]);
});
test('有效备份可无损往返',()=>{
  const before=D.demo('2026-12-15');
  before.tasks[0].title='健身 🏃 <50 分钟';
  assert.deepEqual(D.validate(JSON.parse(JSON.stringify(before))),before);
});
test('拒绝无效日期、时间、分类、重复记录与意外数据类型',()=>{
  const data=D.demo('2026-12-15');
  for(const value of [{id:'" onload="'},{date:'2025-02-29'},{time:'24:10'},{cat:'gone'},{done:1},{title:'  '}]){
    assert.throws(()=>D.validate({...data,tasks:[{...data.tasks[0],...value}]}));
  }
  assert.throws(()=>D.validate({...data,tasks:[data.tasks[0],data.tasks[0]]}));
  assert.throws(()=>D.validate({...data,categories:[data.categories[0],data.categories[0]]}));
  assert.throws(()=>D.validate({...data,version:2}));
  assert.throws(()=>D.validate(null));
});
