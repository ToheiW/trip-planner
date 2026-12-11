#import <AppKit/AppKit.h>
#import <CoreLocation/CoreLocation.h>
#import <Foundation/Foundation.h>
#import <MapKit/MapKit.h>
#include <math.h>
#include <stdint.h>

typedef void (*TPMapEventCallback)(const char *event_json, void *user_data);

static NSColor *tp_color_from_rgb(uint8_t r, uint8_t g, uint8_t b, CGFloat alpha) {
    return [NSColor colorWithSRGBRed:(CGFloat)r / 255.0
                               green:(CGFloat)g / 255.0
                                blue:(CGFloat)b / 255.0
                               alpha:alpha];
}

static NSColor *tp_category_tint_color(NSString *colorKey) {
    if ([colorKey isEqualToString:@"sky"])      return tp_color_from_rgb(0x02, 0x84, 0xc7, 1.0);
    if ([colorKey isEqualToString:@"mint"])     return tp_color_from_rgb(0x05, 0x96, 0x69, 1.0);
    if ([colorKey isEqualToString:@"lavender"]) return tp_color_from_rgb(0x7c, 0x3a, 0xed, 1.0);
    if ([colorKey isEqualToString:@"peach"])    return tp_color_from_rgb(0xea, 0x58, 0x0c, 1.0);
    if ([colorKey isEqualToString:@"rose"])     return tp_color_from_rgb(0xe1, 0x1d, 0x48, 1.0);
    if ([colorKey isEqualToString:@"lemon"])    return tp_color_from_rgb(0xd9, 0x77, 0x06, 1.0);
    if ([colorKey isEqualToString:@"sand"])     return tp_color_from_rgb(0x57, 0x53, 0x4e, 1.0);
    return tp_color_from_rgb(0x78, 0x71, 0x6c, 1.0);
}

static NSColor *tp_warm_cream_color(void) {
    return tp_color_from_rgb(0xf9, 0xf7, 0xf2, 1.0);
}

static NSColor *tp_atlas_teal_color(CGFloat alpha) {
    return tp_color_from_rgb(0x0f, 0x76, 0x6e, alpha);
}

static NSColor *tp_bright_teal_color(CGFloat alpha) {
    return tp_color_from_rgb(0x0d, 0x94, 0x88, alpha);
}

static BOOL tp_strings_equal(NSString *a, NSString *b) {
    if (a == b) return YES;
    if (a == nil || b == nil) return NO;
    return [a isEqualToString:b];
}

@interface TPMapAnnotation : NSObject <MKAnnotation>
@property (nonatomic, copy) NSString *markerId;
@property (nonatomic, copy, nullable) NSString *title;
@property (nonatomic, copy, nullable) NSString *subtitle;
@property (nonatomic, assign) CLLocationCoordinate2D coordinate;
@property (nonatomic, copy, nullable) NSString *categoryColor;
@property (nonatomic, assign) BOOL scheduled;
@property (nonatomic, copy, nullable) NSString *glyphText;
@property (nonatomic, copy) NSString *displayPriority;
@property (nonatomic, copy, nullable) NSString *clusteringIdentifier;
@end

@implementation TPMapAnnotation
@end

@interface TPMapPolyline : MKPolyline
@property (nonatomic, copy) NSString *polylineId;
@property (nonatomic, assign) BOOL dashed;
@property (nonatomic, assign) BOOL highlighted;
@property (nonatomic, assign) BOOL dimmed;
@end

@implementation TPMapPolyline
@end

@interface TPMapPolylineRenderer : MKPolylineRenderer
@property (nonatomic, assign) BOOL tpDashed;
@property (nonatomic, assign) BOOL tpHighlighted;
@property (nonatomic, assign) BOOL tpDimmed;
@end

@implementation TPMapPolylineRenderer

- (void)drawMapRect:(MKMapRect)mapRect
          zoomScale:(MKZoomScale)zoomScale
          inContext:(CGContextRef)context {
    if (self.path == NULL || zoomScale <= 0.0) {
        return;
    }

    CGFloat scale = (CGFloat)zoomScale;
    CGFloat alphaScale = self.tpDimmed ? 0.35 : 1.0;

    CGFloat strokePts = self.tpHighlighted ? 5.5 : (self.tpDashed ? 3.0 : 4.0);
    CGFloat casingPts = self.tpHighlighted ? 8.0 : (self.tpDashed ? 5.0 : 6.5);

    CGContextSaveGState(context);
    CGContextSetLineCap(context, kCGLineCapRound);
    CGContextSetLineJoin(context, kCGLineJoinRound);

    // Pass 1: Crisp white casing
    CGContextAddPath(context, self.path);
    NSColor *casingColor = [NSColor colorWithSRGBRed:1.0 green:1.0 blue:1.0 alpha:0.75 * alphaScale];
    CGContextSetStrokeColorWithColor(context, casingColor.CGColor);
    CGContextSetLineWidth(context, casingPts / scale);
    if (self.tpDashed) {
        CGFloat lengths[2] = { 6.0 / scale, 5.0 / scale };
        CGContextSetLineDash(context, 0.0, lengths, 2);
    }
    CGContextStrokePath(context);

    // Pass 2: Atlas Teal (or bright teal when highlighted) stroke
    CGContextAddPath(context, self.path);
    CGFloat strokeAlpha = self.tpHighlighted ? 0.95 : (self.tpDashed ? 0.78 : 0.88);
    NSColor *strokeColor = self.tpHighlighted
        ? tp_bright_teal_color(strokeAlpha * alphaScale)
        : tp_atlas_teal_color(strokeAlpha * alphaScale);
    CGContextSetStrokeColorWithColor(context, strokeColor.CGColor);
    CGContextSetLineWidth(context, strokePts / scale);
    if (self.tpDashed) {
        CGFloat lengths[2] = { 6.0 / scale, 5.0 / scale };
        CGContextSetLineDash(context, 0.0, lengths, 2);
    } else {
        CGContextSetLineDash(context, 0.0, NULL, 0);
    }
    CGContextStrokePath(context);

    CGContextRestoreGState(context);
}

@end

@interface TPNativeMapController : NSObject <MKMapViewDelegate, NSGestureRecognizerDelegate>
@property (nonatomic, weak) NSWindow *window;
@property (nonatomic, strong) MKMapView *mapView;
@property (nonatomic, strong) NSMutableDictionary<NSString *, TPMapAnnotation *> *annotationsById;
@property (nonatomic, copy, nullable) NSArray *lastPolylinesPayload;
@property (nonatomic, assign) TPMapEventCallback eventCallback;
@property (nonatomic, assign) void *eventUserData;
@property (nonatomic, assign) BOOL suppressingSelectionEvents;
@property (nonatomic, strong) NSClickGestureRecognizer *backgroundClickRecognizer;
@end

@implementation TPNativeMapController

- (instancetype)initWithWindow:(NSWindow *)window
                      callback:(TPMapEventCallback)callback
                      userData:(void *)userData {
    self = [super init];
    if (!self) return nil;

    _window = window;
    _eventCallback = callback;
    _eventUserData = userData;
    _annotationsById = [NSMutableDictionary dictionary];
    _suppressingSelectionEvents = NO;

    MKMapView *mapView = [[MKMapView alloc] initWithFrame:NSZeroRect];
    mapView.delegate = self;
    mapView.appearance = [NSAppearance appearanceNamed:NSAppearanceNameAqua];
    mapView.showsCompass = YES;
    mapView.showsZoomControls = YES;
    mapView.showsScale = YES;
    mapView.hidden = YES;

    [mapView registerClass:[MKMarkerAnnotationView class]
        forAnnotationViewWithReuseIdentifier:@"tp-marker"];
    [mapView registerClass:[MKMarkerAnnotationView class]
        forAnnotationViewWithReuseIdentifier:MKMapViewDefaultClusterAnnotationViewReuseIdentifier];

    NSClickGestureRecognizer *click = [[NSClickGestureRecognizer alloc]
        initWithTarget:self
                action:@selector(handleMapBackgroundClick:)];
    click.delegate = self;
    [mapView addGestureRecognizer:click];
    _backgroundClickRecognizer = click;

    NSView *contentView = window.contentView;
    if (contentView != nil) {
        [contentView addSubview:mapView positioned:NSWindowAbove relativeTo:nil];
    }
    _mapView = mapView;
    return self;
}

- (void)emitEventDictionary:(NSDictionary *)dict {
    if (self.eventCallback == NULL) return;
    NSError *err = nil;
    NSData *data = [NSJSONSerialization dataWithJSONObject:dict options:0 error:&err];
    if (err != nil || data == nil) return;
    NSString *json = [[NSString alloc] initWithData:data encoding:NSUTF8StringEncoding];
    if (json == nil) return;
    self.eventCallback([json UTF8String], self.eventUserData);
}

- (BOOL)gestureRecognizer:(NSGestureRecognizer *)gestureRecognizer
       shouldAttemptToRecognizeWithEvent:(NSEvent *)event {
    if (gestureRecognizer != self.backgroundClickRecognizer) return YES;
    NSPoint locInWindow = event.locationInWindow;
    NSPoint locInMap = [self.mapView convertPoint:locInWindow fromView:nil];
    NSView *hit = [self.mapView hitTest:locInMap];
    NSView *cursor = hit;
    while (cursor != nil && cursor != self.mapView) {
        if ([cursor isKindOfClass:[MKAnnotationView class]] ||
            [cursor isKindOfClass:[NSControl class]]) {
            return NO;
        }
        cursor = cursor.superview;
    }
    return YES;
}

- (void)handleMapBackgroundClick:(NSClickGestureRecognizer *)recognizer {
    if (recognizer.state != NSGestureRecognizerStateEnded) return;
    NSArray<id<MKAnnotation>> *selected = [self.mapView.selectedAnnotations copy];
    if (selected.count > 0) {
        self.suppressingSelectionEvents = YES;
        for (id<MKAnnotation> ann in selected) {
            [self.mapView deselectAnnotation:ann animated:NO];
        }
        self.suppressingSelectionEvents = NO;
    }
    [self emitEventDictionary:@{ @"kind": @"background_clicked" }];
}

- (BOOL)getContentHeight:(double *)outHeight isFlipped:(int *)outIsFlipped {
    NSView *contentView = self.window.contentView;
    if (contentView == nil) return NO;
    if (outHeight != NULL) *outHeight = (double)contentView.bounds.size.height;
    if (outIsFlipped != NULL) *outIsFlipped = contentView.isFlipped ? 1 : 0;
    return YES;
}

- (void)applyAppKitFrame:(NSRect)frame {
    if (!NSEqualRects(self.mapView.frame, frame)) {
        self.mapView.frame = frame;
    }
}

- (void)applyMapStyle:(NSString *)style {
    if ([style isEqualToString:@"satellite"]) {
        self.mapView.mapType = MKMapTypeSatellite;
    } else if ([style isEqualToString:@"hybrid"]) {
        self.mapView.mapType = MKMapTypeHybrid;
    } else {
        self.mapView.mapType = MKMapTypeStandard;
    }
}

- (void)syncWithJsonString:(NSString *)jsonString {
    if (jsonString == nil) return;
    NSData *data = [jsonString dataUsingEncoding:NSUTF8StringEncoding];
    if (data == nil) return;
    NSError *err = nil;
    id parsed = [NSJSONSerialization JSONObjectWithData:data options:0 error:&err];
    if (err != nil || ![parsed isKindOfClass:[NSDictionary class]]) return;

    NSDictionary *payload = (NSDictionary *)parsed;
    BOOL visible = [payload[@"visible"] boolValue];

    if (!visible) {
        self.mapView.hidden = YES;
        return;
    }

    NSString *style = [payload[@"style"] isKindOfClass:[NSString class]] ? payload[@"style"] : @"standard";
    [self applyMapStyle:style];

    // Sync markers by ID
    NSArray *incomingMarkers = [payload[@"markers"] isKindOfClass:[NSArray class]] ? payload[@"markers"] : @[];
    NSMutableSet<NSString *> *incomingIds = [NSMutableSet setWithCapacity:incomingMarkers.count];
    NSMutableArray<TPMapAnnotation *> *toAdd = [NSMutableArray array];
    NSMutableArray<TPMapAnnotation *> *toRemove = [NSMutableArray array];

    for (id item in incomingMarkers) {
        if (![item isKindOfClass:[NSDictionary class]]) continue;
        NSDictionary *m = (NSDictionary *)item;
        NSString *markerId = [m[@"id"] isKindOfClass:[NSString class]] ? m[@"id"] : nil;
        if (markerId.length == 0) continue;

        double lat = [m[@"latitude"] doubleValue];
        double lng = [m[@"longitude"] doubleValue];
        if (!isfinite(lat) || !isfinite(lng)) continue;
        [incomingIds addObject:markerId];

        NSString *title = [m[@"title"] isKindOfClass:[NSString class]] ? m[@"title"] : @"";
        NSString *subtitle = [m[@"subtitle"] isKindOfClass:[NSString class]] ? m[@"subtitle"] : nil;
        NSString *categoryColor = [m[@"categoryColor"] isKindOfClass:[NSString class]] ? m[@"categoryColor"] : nil;
        BOOL scheduled = [m[@"scheduled"] boolValue];
        NSString *glyphText = [m[@"glyphText"] isKindOfClass:[NSString class]] ? m[@"glyphText"] : nil;
        NSString *displayPriority = [m[@"displayPriority"] isKindOfClass:[NSString class]] ? m[@"displayPriority"] : @"high";
        NSString *clusteringId = [m[@"clusteringIdentifier"] isKindOfClass:[NSString class]] ? m[@"clusteringIdentifier"] : nil;

        TPMapAnnotation *existing = self.annotationsById[markerId];
        BOOL unchanged = existing != nil &&
            fabs(existing.coordinate.latitude - lat) < 1e-7 &&
            fabs(existing.coordinate.longitude - lng) < 1e-7 &&
            tp_strings_equal(existing.title, title) &&
            tp_strings_equal(existing.subtitle, subtitle) &&
            tp_strings_equal(existing.categoryColor, categoryColor) &&
            existing.scheduled == scheduled &&
            tp_strings_equal(existing.glyphText, glyphText) &&
            tp_strings_equal(existing.displayPriority, displayPriority) &&
            tp_strings_equal(existing.clusteringIdentifier, clusteringId);

        if (unchanged) continue;

        if (existing != nil) {
            [toRemove addObject:existing];
        }

        TPMapAnnotation *ann = [[TPMapAnnotation alloc] init];
        ann.markerId = markerId;
        ann.title = title;
        ann.subtitle = subtitle;
        ann.coordinate = CLLocationCoordinate2DMake(lat, lng);
        ann.categoryColor = categoryColor;
        ann.scheduled = scheduled;
        ann.glyphText = glyphText;
        ann.displayPriority = displayPriority;
        ann.clusteringIdentifier = clusteringId;

        self.annotationsById[markerId] = ann;
        [toAdd addObject:ann];
    }

    NSArray<NSString *> *existingKeys = [self.annotationsById.allKeys copy];
    for (NSString *key in existingKeys) {
        if (![incomingIds containsObject:key]) {
            TPMapAnnotation *stale = self.annotationsById[key];
            if (stale != nil) {
                [toRemove addObject:stale];
            }
            [self.annotationsById removeObjectForKey:key];
        }
    }

    self.suppressingSelectionEvents = YES;
    if (toRemove.count > 0) {
        [self.mapView removeAnnotations:toRemove];
    }
    if (toAdd.count > 0) {
        [self.mapView addAnnotations:toAdd];
    }

    // Sync polylines (ready for Ticket 04); skip overlay rebuild when payload is unchanged
    NSArray *incomingPolylines = [payload[@"polylines"] isKindOfClass:[NSArray class]] ? payload[@"polylines"] : @[];
    BOOL polylinesUnchanged = self.lastPolylinesPayload != nil &&
        [self.lastPolylinesPayload isEqualToArray:incomingPolylines];
    if (!polylinesUnchanged) {
        self.lastPolylinesPayload = incomingPolylines;
        NSArray<id<MKOverlay>> *currentOverlays = [self.mapView.overlays copy];
        if (currentOverlays.count > 0) {
            [self.mapView removeOverlays:currentOverlays];
        }
        if (incomingPolylines.count > 0) {
            NSMutableArray<TPMapPolyline *> *newOverlays = [NSMutableArray arrayWithCapacity:incomingPolylines.count];
            for (id item in incomingPolylines) {
                if (![item isKindOfClass:[NSDictionary class]]) continue;
                NSDictionary *p = (NSDictionary *)item;
                NSArray *coordsArray = [p[@"coordinates"] isKindOfClass:[NSArray class]] ? p[@"coordinates"] : nil;
                if (coordsArray.count < 2) continue;

                CLLocationCoordinate2D *coords = calloc(coordsArray.count, sizeof(CLLocationCoordinate2D));
                if (coords == NULL) continue;
                NSUInteger count = 0;
                for (id pair in coordsArray) {
                    if (![pair isKindOfClass:[NSArray class]]) continue;
                    NSArray *arr = (NSArray *)pair;
                    if (arr.count < 2) continue;
                    double lat = [arr[0] doubleValue];
                    double lng = [arr[1] doubleValue];
                    if (!isfinite(lat) || !isfinite(lng)) continue;
                    coords[count++] = CLLocationCoordinate2DMake(lat, lng);
                }
                if (count >= 2) {
                    TPMapPolyline *poly = [TPMapPolyline polylineWithCoordinates:coords count:count];
                    poly.polylineId = [p[@"id"] isKindOfClass:[NSString class]] ? p[@"id"] : @"";
                    poly.dashed = [p[@"dashed"] boolValue];
                    poly.highlighted = [p[@"highlighted"] boolValue];
                    poly.dimmed = [p[@"dimmed"] boolValue];
                    [newOverlays addObject:poly];
                }
                free(coords);
            }
            if (newOverlays.count > 0) {
                [self.mapView addOverlays:newOverlays level:MKOverlayLevelAboveRoads];
            }
        }
    }

    // Sync selection state
    NSString *selectedId = [payload[@"selectedMarkerId"] isKindOfClass:[NSString class]]
        ? payload[@"selectedMarkerId"]
        : nil;
    NSArray<id<MKAnnotation>> *currentlySelected = [self.mapView.selectedAnnotations copy];
    if (selectedId.length > 0) {
        TPMapAnnotation *target = self.annotationsById[selectedId];
        for (id<MKAnnotation> ann in currentlySelected) {
            if (ann != target) {
                [self.mapView deselectAnnotation:ann animated:NO];
            }
        }
        if (target != nil && ![currentlySelected containsObject:target]) {
            [self.mapView selectAnnotation:target animated:NO];
        }
    } else if (currentlySelected.count > 0) {
        for (id<MKAnnotation> ann in currentlySelected) {
            [self.mapView deselectAnnotation:ann animated:NO];
        }
    }
    self.suppressingSelectionEvents = NO;

    self.mapView.hidden = NO;
}

- (void)hide {
    self.mapView.hidden = YES;
}

- (void)fitRegionWithCenterLat:(double)centerLat
                     centerLng:(double)centerLng
                  spanLatDelta:(double)spanLatDelta
                  spanLngDelta:(double)spanLngDelta
                      animated:(BOOL)animated {
    if (!isfinite(centerLat) || !isfinite(centerLng) ||
        !isfinite(spanLatDelta) || !isfinite(spanLngDelta)) {
        return;
    }
    double clampedLat = fmax(-85.0, fmin(85.0, centerLat));
    double clampedLng = fmax(-180.0, fmin(180.0, centerLng));
    double clampedSpanLat = fmax(0.002, fmin(160.0, spanLatDelta));
    double clampedSpanLng = fmax(0.002, fmin(340.0, spanLngDelta));

    MKCoordinateRegion region = MKCoordinateRegionMake(
        CLLocationCoordinate2DMake(clampedLat, clampedLng),
        MKCoordinateSpanMake(clampedSpanLat, clampedSpanLng)
    );
    BOOL shouldAnimate = animated && !NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion;
    MKCoordinateRegion fitted = [self.mapView regionThatFits:region];
    if (isfinite(fitted.center.latitude) && isfinite(fitted.center.longitude) &&
        isfinite(fitted.span.latitudeDelta) && isfinite(fitted.span.longitudeDelta) &&
        fitted.span.latitudeDelta > 0.0 && fitted.span.longitudeDelta > 0.0) {
        [self.mapView setRegion:fitted animated:shouldAnimate];
    } else {
        [self.mapView setRegion:region animated:shouldAnimate];
    }
}

- (void)focusMarkerWithId:(NSString *)markerId
                      lat:(double)lat
                      lng:(double)lng
                 animated:(BOOL)animated {
    if (!isfinite(lat) || !isfinite(lng)) return;
    CLLocationCoordinate2D coord = CLLocationCoordinate2DMake(lat, lng);
    MKCoordinateRegion current = self.mapView.region;
    double targetSpanLat = current.span.latitudeDelta;
    double targetSpanLng = current.span.longitudeDelta;
    if (!isfinite(targetSpanLat) || targetSpanLat <= 0.0 || targetSpanLat > 0.08) {
        targetSpanLat = 0.0135;
        double cosLat = fmax(0.15, cos(lat * M_PI / 180.0));
        targetSpanLng = 0.0135 / cosLat;
    }
    BOOL shouldAnimate = animated && !NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion;
    MKCoordinateRegion region = MKCoordinateRegionMake(
        coord,
        MKCoordinateSpanMake(targetSpanLat, targetSpanLng)
    );
    [self.mapView setRegion:region animated:shouldAnimate];

    if (markerId.length > 0) {
        TPMapAnnotation *target = self.annotationsById[markerId];
        if (target != nil) {
            self.suppressingSelectionEvents = YES;
            [self.mapView selectAnnotation:target animated:shouldAnimate];
            self.suppressingSelectionEvents = NO;
        }
    }
}

- (void)destroy {
    self.eventCallback = NULL;
    self.lastPolylinesPayload = nil;
    self.mapView.delegate = nil;
    [self.mapView removeFromSuperview];
    self.mapView = nil;
    [self.annotationsById removeAllObjects];
}

#pragma mark - MKMapViewDelegate

- (nullable MKAnnotationView *)mapView:(MKMapView *)mapView
                     viewForAnnotation:(id<MKAnnotation>)annotation {
    if ([annotation isKindOfClass:[MKClusterAnnotation class]]) {
        MKClusterAnnotation *cluster = (MKClusterAnnotation *)annotation;
        MKMarkerAnnotationView *view = (MKMarkerAnnotationView *)[mapView
            dequeueReusableAnnotationViewWithIdentifier:MKMapViewDefaultClusterAnnotationViewReuseIdentifier
                                          forAnnotation:annotation];
        view.markerTintColor = tp_atlas_teal_color(1.0);
        view.glyphTintColor = [NSColor whiteColor];
        view.glyphText = [NSString stringWithFormat:@"%lu", (unsigned long)cluster.memberAnnotations.count];
        view.displayPriority = MKFeatureDisplayPriorityRequired;
        view.titleVisibility = MKFeatureVisibilityHidden;
        view.canShowCallout = NO;
        return view;
    }

    if ([annotation isKindOfClass:[TPMapAnnotation class]]) {
        TPMapAnnotation *tpAnn = (TPMapAnnotation *)annotation;
        MKMarkerAnnotationView *view = (MKMarkerAnnotationView *)[mapView
            dequeueReusableAnnotationViewWithIdentifier:@"tp-marker"
                                          forAnnotation:annotation];
        NSColor *catColor = tp_category_tint_color(tpAnn.categoryColor);
        if (tpAnn.scheduled) {
            view.markerTintColor = catColor;
            view.glyphTintColor = [NSColor whiteColor];
        } else {
            view.markerTintColor = tp_warm_cream_color();
            view.glyphTintColor = catColor;
        }
        view.glyphText = tpAnn.glyphText.length > 0 ? tpAnn.glyphText : nil;
        view.titleVisibility = MKFeatureVisibilityAdaptive;
        view.subtitleVisibility = MKFeatureVisibilityHidden;
        view.canShowCallout = NO;
        view.clusteringIdentifier = tpAnn.clusteringIdentifier;

        if ([tpAnn.displayPriority isEqualToString:@"required"]) {
            view.displayPriority = MKFeatureDisplayPriorityRequired;
        } else if ([tpAnn.displayPriority isEqualToString:@"low"]) {
            view.displayPriority = MKFeatureDisplayPriorityDefaultLow;
        } else {
            view.displayPriority = MKFeatureDisplayPriorityDefaultHigh;
        }
        return view;
    }

    return nil;
}

- (void)mapView:(MKMapView *)mapView didSelectAnnotationView:(MKAnnotationView *)view {
    if (self.suppressingSelectionEvents) return;

    id<MKAnnotation> annotation = view.annotation;
    if ([annotation isKindOfClass:[MKClusterAnnotation class]]) {
        MKClusterAnnotation *cluster = (MKClusterAnnotation *)annotation;
        MKMapRect zoomRect = MKMapRectNull;
        for (id<MKAnnotation> member in cluster.memberAnnotations) {
            MKMapPoint pt = MKMapPointForCoordinate(member.coordinate);
            MKMapRect ptRect = MKMapRectMake(pt.x, pt.y, 0.1, 0.1);
            zoomRect = MKMapRectIsNull(zoomRect) ? ptRect : MKMapRectUnion(zoomRect, ptRect);
        }
        if (!MKMapRectIsNull(zoomRect)) {
            BOOL animated = !NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion;
            [mapView setVisibleMapRect:zoomRect
                           edgePadding:NSEdgeInsetsMake(60.0, 60.0, 60.0, 60.0)
                              animated:animated];
        }
        self.suppressingSelectionEvents = YES;
        [mapView deselectAnnotation:cluster animated:NO];
        self.suppressingSelectionEvents = NO;
        return;
    }

    if ([annotation isKindOfClass:[TPMapAnnotation class]]) {
        TPMapAnnotation *tpAnn = (TPMapAnnotation *)annotation;
        if (tpAnn.markerId.length > 0) {
            [self emitEventDictionary:@{
                @"kind": @"marker_selected",
                @"markerId": tpAnn.markerId,
            }];
        }
    }
}

- (MKOverlayRenderer *)mapView:(MKMapView *)mapView rendererForOverlay:(id<MKOverlay>)overlay {
    if ([overlay isKindOfClass:[TPMapPolyline class]]) {
        TPMapPolyline *poly = (TPMapPolyline *)overlay;
        TPMapPolylineRenderer *renderer = [[TPMapPolylineRenderer alloc] initWithPolyline:poly];
        renderer.tpDashed = poly.dashed;
        renderer.tpHighlighted = poly.highlighted;
        renderer.tpDimmed = poly.dimmed;
        return renderer;
    }
    return [[MKOverlayRenderer alloc] initWithOverlay:overlay];
}

@end

void *tp_mapview_ensure(void *ns_window_ptr, TPMapEventCallback callback, void *user_data) {
    if (ns_window_ptr == NULL) return NULL;
    NSWindow *window = (__bridge NSWindow *)ns_window_ptr;
    TPNativeMapController *controller = [[TPNativeMapController alloc]
        initWithWindow:window
              callback:callback
              userData:user_data];
    if (controller == nil) return NULL;
    return (void *)CFBridgingRetain(controller);
}

int tp_mapview_content_metrics(void *controller_ptr, double *out_height, int *out_is_flipped) {
    if (controller_ptr == NULL) return 0;
    TPNativeMapController *controller = (__bridge TPNativeMapController *)controller_ptr;
    return [controller getContentHeight:out_height isFlipped:out_is_flipped] ? 1 : 0;
}

void tp_mapview_set_frame(void *controller_ptr, double x, double y, double width, double height) {
    if (controller_ptr == NULL) return;
    TPNativeMapController *controller = (__bridge TPNativeMapController *)controller_ptr;
    [controller applyAppKitFrame:NSMakeRect((CGFloat)x, (CGFloat)y, (CGFloat)width, (CGFloat)height)];
}

void tp_mapview_sync(void *controller_ptr, const char *payload_json) {
    if (controller_ptr == NULL || payload_json == NULL) return;
    TPNativeMapController *controller = (__bridge TPNativeMapController *)controller_ptr;
    NSString *json = [NSString stringWithUTF8String:payload_json];
    [controller syncWithJsonString:json];
}

void tp_mapview_hide(void *controller_ptr) {
    if (controller_ptr == NULL) return;
    TPNativeMapController *controller = (__bridge TPNativeMapController *)controller_ptr;
    [controller hide];
}

void tp_mapview_fit_region(
    void *controller_ptr,
    double center_lat,
    double center_lng,
    double span_lat_delta,
    double span_lng_delta,
    int animated
) {
    if (controller_ptr == NULL) return;
    TPNativeMapController *controller = (__bridge TPNativeMapController *)controller_ptr;
    [controller fitRegionWithCenterLat:center_lat
                             centerLng:center_lng
                          spanLatDelta:span_lat_delta
                          spanLngDelta:span_lng_delta
                              animated:(animated != 0)];
}

void tp_mapview_focus_marker(
    void *controller_ptr,
    const char *marker_id,
    double lat,
    double lng,
    int animated
) {
    if (controller_ptr == NULL) return;
    TPNativeMapController *controller = (__bridge TPNativeMapController *)controller_ptr;
    NSString *mid = marker_id != NULL ? [NSString stringWithUTF8String:marker_id] : nil;
    [controller focusMarkerWithId:mid lat:lat lng:lng animated:(animated != 0)];
}

void tp_mapview_destroy(void *controller_ptr) {
    if (controller_ptr == NULL) return;
    TPNativeMapController *controller = (__bridge_transfer TPNativeMapController *)controller_ptr;
    [controller destroy];
}
