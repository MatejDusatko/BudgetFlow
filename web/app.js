const $=id=>document.getElementById(id);
let entries=[],editing=null;
const localDate=()=>{const d=new Date();return [d.getFullYear(),String(d.getMonth()+1).padStart(2,'0'),String(d.getDate()).padStart(2,'0')].join('-');};
const money=c=>(c/100).toLocaleString(undefined,{minimumFractionDigits:2,maximumFractionDigits:2});
function el(tag,cls,text){const n=document.createElement(tag);if(cls)n.className=cls;if(text!==undefined)n.textContent=text;return n;}
async function api(path,options={}){const r=await fetch('/api/entries'+path,{...options,headers:{'Content-Type':'application/json'}});const j=await r.json();if(!r.ok)throw Error(j.error||'Request failed.');return j;}
function render(){
 const rows=entries.filter(e=>e.date.startsWith($('month').value));
 const income=rows.filter(e=>e.kind==='income').reduce((a,e)=>a+e.amount_cents,0);
 const expense=rows.filter(e=>e.kind==='expense').reduce((a,e)=>a+e.amount_cents,0);
 $('income').textContent=money(income);$('expense').textContent=money(expense);$('balance').textContent=money(income-expense);
 const cats=new Map();for(const e of rows.filter(e=>e.kind==='expense'))cats.set(e.category,(cats.get(e.category)||0)+e.amount_cents);
 $('categories').replaceChildren(...[...cats].sort((a,b)=>b[1]-a[1]).map(([name,value])=>{
   const box=el('div','category'),head=el('div','head'),bar=el('div','bar'),fill=el('i');
   head.append(el('span','',name),el('strong','',money(value)));fill.style.width=(expense?value/expense*100:0)+'%';bar.append(fill);box.append(head,bar);return box;
 }));
 if(!cats.size)$('categories').append(el('p','muted','No expenses this month.'));
 $('ledger').replaceChildren(...rows.map(e=>{
   const row=el('div','entry'),head=el('div','head'),label=el('div','');
   label.append(el('strong','',e.category),el('small','',e.date+(e.note?' · '+e.note:'')));
   const right=el('div','head'),edit=el('button','secondary','Edit');edit.onclick=()=>open(e);
   right.append(el('span','amount '+e.kind,(e.kind==='income'?'+':'−')+money(e.amount_cents)),edit);
   head.append(label,right);row.append(head);return row;
 }));
 if(!rows.length)$('ledger').append(el('p','muted','No entries for this month.'));
}
async function load(){entries=await api('');render();}
function open(e=null){editing=e?.id??null;$('editor-title').textContent=e?'Edit entry':'Add entry';
 $('kind').value=e?.kind||'expense';$('amount').value=e?(e.amount_cents/100).toFixed(2):'';
 $('category').value=e?.category||'';$('date').value=e?.date||localDate();$('note').value=e?.note||'';
 $('form-error').textContent='';$('editor').showModal();$('amount').focus();
}
$('new').onclick=()=>open();$('cancel').onclick=()=>$('editor').close();
$('form').onsubmit=async e=>{e.preventDefault();const body={kind:$('kind').value,amount_cents:Math.round(Number($('amount').value)*100),
 category:$('category').value,date:$('date').value,note:$('note').value};
 try{await api(editing===null?'':'/'+editing,{method:editing===null?'POST':'PUT',body:JSON.stringify(body)});
 $('editor').close();$('month').value=body.date.slice(0,7);await load();}catch(err){$('form-error').textContent=err.message;}};
$('export').onclick=()=>{const blob=new Blob([JSON.stringify(entries,null,2)],{type:'application/json'}),url=URL.createObjectURL(blob);
 const a=document.createElement('a');a.href=url;a.download='budgetflow.json';a.click();URL.revokeObjectURL(url);};
$('month').value=localDate().slice(0,7);$('month').onchange=render;
load().catch(e=>{$('error').textContent=e.message;});
