#import <Foundation/Foundation.h>

void togok_volumes(void *context, void (*add)(void *, const char *, const char *, int)) {
    @autoreleasepool {
        NSArray *keys = @[NSURLVolumeLocalizedNameKey, NSURLVolumeIsLocalKey, NSURLVolumeIsInternalKey];
        NSArray<NSURL *> *urls = [NSFileManager.defaultManager mountedVolumeURLsIncludingResourceValuesForKeys:keys
            options:NSVolumeEnumerationSkipHiddenVolumes];
        for (NSURL *url in urls) {
            NSDictionary *values = [url resourceValuesForKeys:keys error:nil];
            if (![values[NSURLVolumeIsLocalKey] boolValue]) continue;
            NSNumber *internal = values[NSURLVolumeIsInternalKey];
            NSString *name = values[NSURLVolumeLocalizedNameKey] ?: url.lastPathComponent;
            add(context, url.fileSystemRepresentation, name.UTF8String, internal ? internal.intValue : -1);
        }
    }
}
