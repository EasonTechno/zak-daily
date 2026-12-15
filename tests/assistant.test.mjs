import test from 'node:test';
import assert from 'node:assert/strict';
import D from '../web/model.js';
import { createRequire } from 'node:module';
const {endpoint,aiDrafts,aiOrder}=createRequire(import.meta.url)('../web/assistant.js');
const categories=D.fresh().categories;
const date='2027-03-14';

test('AI connections need an explicit HTTPS chat endpoint on a DNS domain',()=>{
  const url='https://api.example.org/v1/chat/completions';
  assert.equal(endpoint(url),url);
  for(const invalid of [null,{},'https://api.example.org/v1',url+'?secret=foo',url+'#anchor',
    url.replace('https:','http:'),url.replace('api.','user@api.'),url.replace('api.','/api.'),
    ...['localhost','127.0.0.1','[::1]','device.local','service.lan'].map(host=>'https://'+host+'/chat/completions')])
    assert.equal(endpoint(invalid),'');
});

test('AI drafts only use whitelisted fields, repeat types and local category ids',()=>{
  const result=aiDrafts(JSON.stringify({tasks:[
    {title:'  Review  ',important:true,category:'工作',duration:45,subtasks:[' check ', 'sign off'],repeat:'weekly',
      id:'foreign',done:true,remind:true,sample:true,nextId:'other',time:'09:00'},
    {title:'未分类',category:'unknown',cat:'c1',important:'false'}
  ]}),categories,date);
  assert.deepEqual(result[0],{
    title:'Review',date,time:'09:00',duration:45,important:true,cat:'c0',repeat:'weekly',
    notes:'',subtasks:[{title:'check',done:false},{title:'sign off',done:false}],done:false,remind:false
  });
  assert.equal(result[1].cat,'');
  assert.equal(result[1].important,false);
  assert.equal(result[1].duration,30);
  assert.equal(result[1].time,'');
  assert.equal(result[1].repeat,'none');
  assert.equal(aiDrafts('```json\n{"tasks":[{"title":"OK"}]}\n```',categories,date)[0].title,'OK');
});

test('reject invalid AI plans in full so one malformed draft cannot silently change the batch',()=>{
  for(const invalid of [{title:''},{title:'a'.repeat(151)},{title:'\u202e'}, {date:'2027-02-29'},
    {time:'24:00'},{time:0},{duration:-1},{duration:1441},{duration:2.5},
    {subtasks:[{}]},{subtasks:Array(101).fill('x')},{repeat:'once'},{repeat:'__proto__'}]){
    const raw=JSON.stringify({tasks:[{title:'ok'},{title:'second',...invalid}]});
    assert.throws(()=>aiDrafts(raw,categories,date));
  }
  for(const raw of ['', 'null','[]','{"tasks":[]}',JSON.stringify({tasks:Array(101).fill({title:'x'})})])
    assert.throws(()=>aiDrafts(raw,categories,date));
});

test('the model can reorder provided tasks only, without changing tasks or choosing times',()=>{
  const tasks=Object.freeze([{id:'one'},{id:'two'}].map(Object.freeze));
  assert.deepEqual(aiOrder('{"order":[2,1],"time":"01:00"}',tasks),[tasks[1],tasks[0]]);
  for(const order of [[1,1],[1],[0,1],[1,'2'],[2,3],[1,2,3]])
    assert.throws(()=>aiOrder(JSON.stringify({order}),tasks));
});
