package com.zakdaily.app;

import java.io.IOException;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.*;
import java.util.concurrent.atomic.AtomicReference;

/** No redirects, ambient authorization or plaintext transfers. */
final class WebDavClient {
    interface Result {void accept(int status,String tag,String body,String error);}
    private final ScheduledExecutorService worker=Executors.newScheduledThreadPool(2);
    private final AtomicReference<CompletionTransport> active=new AtomicReference<>();
    void cancel(){
        CompletionTransport current=active.getAndSet(null);
        if(current!=null)current.cancel();
    }
    void close(){cancel();worker.shutdownNow();}

    void submit(String url,String user,String password,String tag,String encrypted,Result done){
        CompletionTransport transport=new CompletionTransport();
        if(!active.compareAndSet(null,transport)){done.accept(0,"","","请等待同步完成");return;}
        ScheduledFuture<?> timeout=worker.schedule(()->{
            if(active.compareAndSet(transport,null)){
                transport.cancel();done.accept(0,"","","同步超时，请重新预览");
            }
        },60,TimeUnit.SECONDS);
        worker.execute(()->{
            int status=0;String version="",body="",error="";
            try{
                URI uri=CompletionTransport.syncEndpoint(url);
                byte[] json=encrypted==null?null:SyncEnvelope.checked(encrypted).getBytes(StandardCharsets.US_ASCII);
                CompletionTransport.Response response=transport.sync(uri,json==null?"GET":"PUT",user,password,tag,json);
                status=response.status;version=response.etag;
                if(json==null){
                    if(version.isEmpty())error="此 WebDAV 服务未提供强 ETag，无法安全同步。";
                    else body=SyncEnvelope.checked(response.body);
                }
            }catch(CompletionTransport.HttpError e){
                status=e.status;
                if(status==401||status==403)error="无访问权限，请检查用户名和应用密码。";
                else if(status==412)error="云端已变化，请重新预览同步。";
                else if(status>=300&&status<400)error="不允许重定向，请使用最终 HTTPS 文件地址。";
                else error="WebDAV 返回 HTTP "+status;
            }catch(IOException e){
                error="网络、证书或文件大小异常，请检查 WebDAV 连接。";
            }catch(RuntimeException invalid){
                error="请检查公网 HTTPS 地址、账号和加密文件格式。";
            }
            timeout.cancel(false);
            if(active.compareAndSet(transport,null))done.accept(status,version,body,error);
        });
    }
}
