package com.hippo.ehviewer.bridge.gallery;
import java.nio.file.*;
import java.util.*;

class PreviewPagingBridgeKt {
    private static native int[] nativePreviewPagingV1(int operation,int[] facts);
    // Original PagingUtils/GalleryDetailContent arithmetic, Java Int semantics.
    private static int offset(int kind,int key,int load,int count){
        if(kind==1)return key<load?0:key-load;
        if(kind==2)return key;
        return key>=count?Math.max(0,count-load):key;
    }
    public static void main(String[] args) {
        System.load(Path.of(args[0]).toAbsolutePath().toString());
        int[] values={Integer.MIN_VALUE,-3,-1,0,1,2,19,20,21,45,100,Integer.MAX_VALUE};
        for(int kind=0;kind<=2;kind++)for(int key:values)for(int load:values)for(int count:values){
            int up=offset(kind,key,load,count);
            int limit=kind==1&&key<load?key:load;
            int end=Math.min(up+limit-1,count-1);
            boolean empty=up>end;
            int[] expected={up,end,up<=0||empty?0:1,up<=0||empty?0:up,end==count-1?0:1,end==count-1?0:end+1,up,count-end-1};
            if(!Arrays.equals(expected,nativePreviewPagingV1(1,new int[]{kind,key,load,count})))throw new AssertionError("Window mismatch "+kind+" "+key+" "+load+" "+count);
        }
        for(int anchor:values)for(int initial:values){
            int[] expected={1,Math.max(0,anchor-initial/2)};
            if(!Arrays.equals(expected,nativePreviewPagingV1(0,new int[]{1,anchor,initial})))throw new AssertionError("Refresh key mismatch");
        }
        if(!Arrays.equals(new int[]{0,0},nativePreviewPagingV1(0,new int[]{0,0,20})))throw new AssertionError("Null refresh key");
        Random random=new Random(7);
        for(int round=0;round<500;round++){
            int pageSize=1+random.nextInt(40),start=random.nextInt(200),end=start-1+random.nextInt(90);
            int[] facts=new int[3+Math.max(0,end-start+1)];
            facts[0]=pageSize;facts[1]=start;facts[2]=end;
            LinkedHashSet<Integer> expected=new LinkedHashSet<>();
            for(int position=start;position<=end;position++){
                int present=random.nextInt(3)==0?1:0;
                facts[3+position-start]=present;
                if(present==0)expected.add(position/pageSize);
            }
            int[] actual=nativePreviewPagingV1(2,facts);
            if(!Arrays.equals(expected.stream().mapToInt(Integer::intValue).toArray(),actual))throw new AssertionError("Missing pages mismatch");
        }
        try{nativePreviewPagingV1(2,new int[]{0,0,0,0});throw new AssertionError("Zero page size accepted");}
        catch(ArithmeticException expected){if(!"/ by zero".equals(expected.getMessage()))throw new AssertionError("Division message");}
        if(nativePreviewPagingV1(2,new int[]{0,0,0,1}).length!=0)throw new AssertionError("Cached zero-size window divided");
        Object[][] bad={{1,null},{1,new int[]{9,0,0,0}},{2,new int[]{1,0,1,0}},{0,new int[]{0,1,0}},{2,new int[1048577]},{3,new int[0]}};
        for(Object[] item:bad){
            try{nativePreviewPagingV1((Integer)item[0],(int[])item[1]);throw new AssertionError("Invalid frame accepted");}catch(RuntimeException expected){}
        }
        System.out.println("Preview paging JNI: Int windows, refresh keys, distinct missing pages and Java division passed");
    }
}
