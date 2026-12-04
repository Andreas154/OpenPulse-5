// Thin native bridge to Apple's public *classic* IOBluetooth L2CAP APIs.
#import <Foundation/Foundation.h>
#import <IOBluetooth/IOBluetooth.h>
#import <CoreFoundation/CoreFoundation.h>
#include <stdint.h>
#include <string.h>

typedef void (*op_device_cb)(void *, const char *, const char *);

// The channel retains its delegate. Clear that relationship explicitly on close.
@interface OPChannel : NSObject <IOBluetoothL2CAPChannelDelegate>
@property (nonatomic, strong) IOBluetoothL2CAPChannel *channel;
@property (nonatomic, strong) NSMutableArray<NSData *> *inbox;
@property (atomic, assign) BOOL closed;
@end

@implementation OPChannel
- (void)l2capChannelData:(IOBluetoothL2CAPChannel *)unused
                    data:(void *)data length:(size_t)size {
    @synchronized(self) {
        if (self.closed) return;
        // Never allow an unconsumed channel or a malformed packet to grow memory.
        if (size == 0 || size > 1024 || self.inbox.count >= 128) {
            self.closed = YES;
            return;
        }
        [self.inbox addObject:[NSData dataWithBytes:data length:size]];
    }
}
- (void)l2capChannelClosed:(IOBluetoothL2CAPChannel *)unused { self.closed = YES; }
@end

void op_devices(void *context, op_device_cb cb) {
    @autoreleasepool {
        for (IOBluetoothDevice *dev in [IOBluetoothDevice pairedDevices]) {
            NSString *addr = [dev.addressString stringByReplacingOccurrencesOfString:@"-" withString:@":"];
            if (addr && dev.name) cb(context, addr.UTF8String, dev.name.UTF8String);
        }
    }
}

void *op_open(const char *address, int32_t *status) {
    @autoreleasepool {
        // Select from paired devices rather than silently initiating pairing.
        NSString *wanted = [NSString stringWithUTF8String:address];
        IOBluetoothDevice *device = nil;
        for (IOBluetoothDevice *dev in [IOBluetoothDevice pairedDevices]) {
            NSString *addr = [dev.addressString stringByReplacingOccurrencesOfString:@"-" withString:@":"];
            if (addr && [addr caseInsensitiveCompare:wanted] == NSOrderedSame) { device = dev; break; }
        }
        if (!device) { *status = kIOReturnNotFound; return NULL; }
        OPChannel *ctx = [[OPChannel alloc] init];
        ctx.inbox = [[NSMutableArray alloc] init];
        IOBluetoothL2CAPChannel *channel = nil;
        *status = [device openL2CAPChannelSync:&channel withPSM:0x001f delegate:ctx];
        if (*status != kIOReturnSuccess || !channel) {
            [channel setDelegate:nil];
            [channel closeChannel];
            return NULL;
        }
        ctx.channel = channel;
        return (__bridge_retained void *)ctx;
    }
}

int32_t op_send(void *handle, const uint8_t *bytes, uint16_t n) {
    @autoreleasepool {
        OPChannel *ctx = (__bridge OPChannel *)handle;
        if (ctx.closed) return kIOReturnNotOpen;
        if (n > ctx.channel.outgoingMTU) return kIOReturnMessageTooLarge;
        return [ctx.channel writeSync:(void *)bytes length:n];
    }
}

// Read on the thread that opened the channel. Pump its run loop while waiting;
// also synchronize the delegate queue if the OS delivers on another thread.
int op_read(void *handle, uint8_t *out, size_t cap, uint32_t timeout_ms) {
    @autoreleasepool {
        OPChannel *ctx = (__bridge OPChannel *)handle;
        double end = NSProcessInfo.processInfo.systemUptime + timeout_ms / 1000.0;
        BOOL pumped = NO;
        for (;;) {
            @synchronized(ctx) {
                if (ctx.inbox.count) {
                    NSData *packet = ctx.inbox.firstObject;
                    [ctx.inbox removeObjectAtIndex:0];
                    if (packet.length > cap) return -1;
                    memcpy(out, packet.bytes, packet.length);
                    return (int)packet.length;
                }
                if (ctx.closed) return -1;
            }
            double left = end - NSProcessInfo.processInfo.systemUptime;
            if (left <= 0 && pumped) return 0;
            double wait = MAX(0.0, MIN(0.02, left));
            SInt32 result = CFRunLoopRunInMode(kCFRunLoopDefaultMode, wait, true);
            // No sources on this loop: the framework may deliver elsewhere.
            if (result == kCFRunLoopRunFinished && wait > 0) {
                [NSThread sleepForTimeInterval:wait];
            }
            pumped = YES;
        }
    }
}

void op_close(void *handle) {
    @autoreleasepool {
        OPChannel *ctx = (__bridge_transfer OPChannel *)handle;
        [ctx.channel setDelegate:nil];
        [ctx.channel closeChannel];
        ctx.channel = nil;
        // Never close the device connection, which may be carrying music.
    }
}
