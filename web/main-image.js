input.addEventListener('paste',async event=>{
 const image=[...(event.clipboardData?.items||[])].find(item=>item.kind==='file'&&item.type.startsWith('image/'))?.getAsFile();
 if(!image)return;event.preventDefault();if(image.size>36_000_000){showMessage('图片过大，请缩小后粘贴',true);return;}
 const version=++mainVersion,task=++mainTask;mainButton('正在识别图片');clearMainOutput('正在识别图片…');
 try{
  const data=await new Promise((resolve,reject)=>{const reader=new FileReader();reader.onload=()=>resolve(reader.result);reader.onerror=()=>reject(Error('无法读取图片'));reader.readAsDataURL(image)});
  if(task!==mainTask||version!==mainVersion)return;
  const result=await invoke('main_paste_image',{data,source:source.value,target:target.value});
  if(task!==mainTask||version!==mainVersion)return;
  input.value=result;$('count').textContent=result.length+' 字符';clearMainOutput();await translate();
 }catch(e){if(task===mainTask){clearMainOutput();showMessage(String(e),true)}}finally{if(task===mainTask)mainButton();}
});
