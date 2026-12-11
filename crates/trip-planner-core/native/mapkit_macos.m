#import <Foundation/Foundation.h>
#import <MapKit/MapKit.h>
#import <CoreLocation/CoreLocation.h>
#include <stdatomic.h>
#include <stdlib.h>
#include <string.h>

@interface TPMapKitWaitBox : NSObject {
    _Atomic(BOOL) _done;
}
@property (nonatomic, strong) id payload;
@property (nonatomic, strong) NSString *errorMessage;
- (void)markDone;
- (BOOL)isDone;
@end

@implementation TPMapKitWaitBox
- (instancetype)init {
    self = [super init];
    if (self) {
        atomic_init(&_done, NO);
    }
    return self;
}
- (void)markDone {
    atomic_store(&_done, YES);
}
- (BOOL)isDone {
    return atomic_load(&_done);
}
@end

static NSString *tp_format_placemark_address(MKPlacemark *placemark) {
    if (placemark == nil) {
        return nil;
    }
    NSString *title = [placemark.title stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceAndNewlineCharacterSet]];
    if (title.length > 0) {
        return title;
    }

    NSMutableArray<NSString *> *parts = [NSMutableArray array];
    NSString *street = nil;
    if (placemark.subThoroughfare.length > 0 && placemark.thoroughfare.length > 0) {
        street = [NSString stringWithFormat:@"%@ %@", placemark.subThoroughfare, placemark.thoroughfare];
    } else if (placemark.thoroughfare.length > 0) {
        street = placemark.thoroughfare;
    }
    if (street.length > 0) [parts addObject:street];
    if (placemark.locality.length > 0) [parts addObject:placemark.locality];
    if (placemark.administrativeArea.length > 0) [parts addObject:placemark.administrativeArea];
    if (placemark.country.length > 0) [parts addObject:placemark.country];

    if (parts.count == 0) {
        return nil;
    }
    return [parts componentsJoinedByString:@", "];
}

static BOOL tp_wait_until_done(TPMapKitWaitBox *box, dispatch_semaphore_t sem, double timeoutSeconds) {
    if (timeoutSeconds <= 0.0) {
        return [box isDone];
    }
    if ([NSThread isMainThread]) {
        CFAbsoluteTime deadline = CFAbsoluteTimeGetCurrent() + timeoutSeconds;
        while (![box isDone]) {
            CFAbsoluteTime remaining = deadline - CFAbsoluteTimeGetCurrent();
            if (remaining <= 0.0) {
                break;
            }
            CFTimeInterval slice = remaining < 0.05 ? remaining : 0.05;
            CFRunLoopRunInMode(kCFRunLoopDefaultMode, slice, true);
        }
        return [box isDone];
    } else {
        dispatch_time_t timeout = dispatch_time(DISPATCH_TIME_NOW, (int64_t)(timeoutSeconds * (double)NSEC_PER_SEC));
        long waited = dispatch_semaphore_wait(sem, timeout);
        return (waited == 0 && [box isDone]) ? YES : NO;
    }
}

static char *tp_strdup_nsstring(NSString *str) {
    if (str == nil) {
        return NULL;
    }
    const char *utf8 = [str UTF8String];
    if (utf8 == NULL) {
        return NULL;
    }
    return strdup(utf8);
}

static NSDate *tp_transit_daytime_departure_date(void) {
    NSCalendar *calendar = [NSCalendar currentCalendar];
    NSDate *now = [NSDate date];
    NSDateComponents *comps = [calendar components:(NSCalendarUnitYear | NSCalendarUnitMonth | NSCalendarUnitDay) fromDate:now];
    comps.hour = 12;
    comps.minute = 0;
    comps.second = 0;
    NSDate *todayMidday = [calendar dateFromComponents:comps];
    if (todayMidday != nil && [todayMidday timeIntervalSinceDate:now] > 0) {
        return todayMidday;
    }
    NSDateComponents *oneDay = [[NSDateComponents alloc] init];
    oneDay.day = 1;
    NSDate *tomorrowMidday = [calendar dateByAddingComponents:oneDay toDate:(todayMidday ?: now) options:0];
    return tomorrowMidday ?: now;
}

void tp_mapkit_free_string(char *ptr) {
    if (ptr != NULL) {
        free(ptr);
    }
}

char *tp_mapkit_search_locations(
    const char *query,
    int has_region,
    double center_lat,
    double center_lng,
    double span_lat_delta,
    double span_lng_delta,
    double timeout_seconds,
    char **error_out
) {
    @autoreleasepool {
        if (error_out != NULL) {
            *error_out = NULL;
        }
        if (query == NULL) {
            if (error_out != NULL) *error_out = strdup("Search query cannot be null");
            return NULL;
        }
        NSString *queryStr = [[NSString stringWithUTF8String:query]
            stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceAndNewlineCharacterSet]];
        if (queryStr.length == 0) {
            return strdup("[]");
        }

        double effectiveTimeout = timeout_seconds > 0.0 ? timeout_seconds : 8.0;

        MKLocalSearchRequest *request = [[MKLocalSearchRequest alloc] init];
        request.naturalLanguageQuery = queryStr;
        if (has_region != 0) {
            CLLocationCoordinate2D center = CLLocationCoordinate2DMake(center_lat, center_lng);
            if (CLLocationCoordinate2DIsValid(center)) {
                double latDelta = span_lat_delta > 0.01 ? span_lat_delta : 0.2;
                double lngDelta = span_lng_delta > 0.01 ? span_lng_delta : 0.2;
                if (latDelta > 180.0) latDelta = 180.0;
                if (lngDelta > 360.0) lngDelta = 360.0;
                request.region = MKCoordinateRegionMake(center, MKCoordinateSpanMake(latDelta, lngDelta));
            }
        }

        TPMapKitWaitBox *box = [[TPMapKitWaitBox alloc] init];
        dispatch_semaphore_t sem = dispatch_semaphore_create(0);

        MKLocalSearch *search = [[MKLocalSearch alloc] initWithRequest:request];
        [search startWithCompletionHandler:^(MKLocalSearchResponse * _Nullable response, NSError * _Nullable error) {
            if (error != nil) {
                // MKErrorPlacemarkNotFound (code 4) means empty search results, not a transport failure.
                if ([error.domain isEqualToString:MKErrorDomain] && error.code == MKErrorPlacemarkNotFound) {
                    box.payload = @[];
                } else {
                    box.errorMessage = error.localizedDescription ?: @"MapKit location search failed";
                }
            } else if (response != nil) {
                NSMutableArray<NSDictionary *> *items = [NSMutableArray array];
                NSUInteger limit = MIN(response.mapItems.count, (NSUInteger)10);
                for (NSUInteger i = 0; i < limit; i++) {
                    MKMapItem *item = response.mapItems[i];
                    if (item.placemark == nil) {
                        continue;
                    }
                    CLLocationCoordinate2D coord = item.placemark.coordinate;
                    if (!CLLocationCoordinate2DIsValid(coord)) {
                        continue;
                    }
                    NSString *name = [item.name stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceAndNewlineCharacterSet]];
                    if (name.length == 0) {
                        name = [item.placemark.name stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceAndNewlineCharacterSet]];
                    }
                    if (name.length == 0) {
                        continue;
                    }
                    NSString *address = tp_format_placemark_address(item.placemark);
                    NSMutableDictionary *dict = [NSMutableDictionary dictionaryWithDictionary:@{
                        @"name": name,
                        @"latitude": @(coord.latitude),
                        @"longitude": @(coord.longitude),
                    }];
                    if (address.length > 0 && ![address isEqualToString:name]) {
                        dict[@"address"] = address;
                    }
                    [items addObject:dict];
                }
                box.payload = items;
            } else {
                box.payload = @[];
            }
            [box markDone];
            dispatch_semaphore_signal(sem);
        }];

        BOOL completed = tp_wait_until_done(box, sem, effectiveTimeout);
        if (!completed) {
            [search cancel];
            if (error_out != NULL) {
                *error_out = strdup("MapKit location search timed out");
            }
            return NULL;
        }

        if (box.errorMessage != nil) {
            if (error_out != NULL) {
                *error_out = tp_strdup_nsstring(box.errorMessage);
            }
            return NULL;
        }

        NSError *jsonError = nil;
        NSData *jsonData = [NSJSONSerialization dataWithJSONObject:(box.payload ?: @[]) options:0 error:&jsonError];
        if (jsonData == nil || jsonError != nil) {
            if (error_out != NULL) {
                *error_out = tp_strdup_nsstring(jsonError.localizedDescription ?: @"Failed to serialize MapKit results");
            }
            return NULL;
        }
        NSString *jsonStr = [[NSString alloc] initWithData:jsonData encoding:NSUTF8StringEncoding];
        return tp_strdup_nsstring(jsonStr ?: @"[]");
    }
}

static MKDirectionsRequest *tp_build_directions_request(
    CLLocationCoordinate2D originCoord,
    CLLocationCoordinate2D destCoord,
    MKDirectionsTransportType transportType
) {
    MKPlacemark *originPlacemark = [[MKPlacemark alloc] initWithCoordinate:originCoord];
    MKPlacemark *destPlacemark = [[MKPlacemark alloc] initWithCoordinate:destCoord];
    MKDirectionsRequest *request = [[MKDirectionsRequest alloc] init];
    request.source = [[MKMapItem alloc] initWithPlacemark:originPlacemark];
    request.destination = [[MKMapItem alloc] initWithPlacemark:destPlacemark];
    request.transportType = transportType;
    request.requestsAlternateRoutes = NO;
    if (transportType == MKDirectionsTransportTypeTransit) {
        request.departureDate = tp_transit_daytime_departure_date();
    }
    return request;
}

static NSString *tp_serialize_mkpolyline(MKPolyline *polyline) {
    if (polyline == nil || polyline.pointCount < 2) {
        return nil;
    }
    NSUInteger count = polyline.pointCount;
    CLLocationCoordinate2D *coords = calloc(count, sizeof(CLLocationCoordinate2D));
    if (coords == NULL) {
        return nil;
    }
    [polyline getCoordinates:coords range:NSMakeRange(0, count)];

    NSMutableArray<NSArray<NSNumber *> *> *points = [NSMutableArray arrayWithCapacity:count];
    for (NSUInteger i = 0; i < count; i++) {
        CLLocationCoordinate2D c = coords[i];
        if (!CLLocationCoordinate2DIsValid(c) || !isfinite(c.latitude) || !isfinite(c.longitude)) {
            continue;
        }
        [points addObject:@[@(c.latitude), @(c.longitude)]];
    }
    free(coords);

    if (points.count < 2) {
        return nil;
    }

    NSError *jsonError = nil;
    NSData *jsonData = [NSJSONSerialization dataWithJSONObject:points options:0 error:&jsonError];
    if (jsonData == nil || jsonError != nil) {
        return nil;
    }
    return [[NSString alloc] initWithData:jsonData encoding:NSUTF8StringEncoding];
}

int tp_mapkit_calculate_route(
    double origin_lat,
    double origin_lng,
    double dest_lat,
    double dest_lng,
    const char *travel_mode,
    int include_polyline,
    double timeout_seconds,
    double *distance_meters_out,
    double *duration_seconds_out,
    char **polyline_json_out,
    char **error_out
) {
    @autoreleasepool {
        if (error_out != NULL) {
            *error_out = NULL;
        }
        if (polyline_json_out != NULL) {
            *polyline_json_out = NULL;
        }
        if (distance_meters_out == NULL || duration_seconds_out == NULL || travel_mode == NULL) {
            if (error_out != NULL) *error_out = strdup("Invalid arguments to MapKit route calculation");
            return 1;
        }

        CLLocationCoordinate2D originCoord = CLLocationCoordinate2DMake(origin_lat, origin_lng);
        CLLocationCoordinate2D destCoord = CLLocationCoordinate2DMake(dest_lat, dest_lng);
        if (!CLLocationCoordinate2DIsValid(originCoord) || !CLLocationCoordinate2DIsValid(destCoord)) {
            if (error_out != NULL) *error_out = strdup("Invalid origin or destination coordinates");
            return 1;
        }

        MKDirectionsTransportType transportType = MKDirectionsTransportTypeAutomobile;
        if (strcmp(travel_mode, "driving") == 0) {
            transportType = MKDirectionsTransportTypeAutomobile;
        } else if (strcmp(travel_mode, "transit") == 0) {
            transportType = MKDirectionsTransportTypeTransit;
        } else if (strcmp(travel_mode, "walking") == 0) {
            transportType = MKDirectionsTransportTypeWalking;
        } else {
            if (error_out != NULL) *error_out = strdup("Unsupported travel mode");
            return 1;
        }

        double totalTimeout = timeout_seconds > 0.0 ? timeout_seconds : 8.0;
        CFAbsoluteTime startTime = CFAbsoluteTimeGetCurrent();
        BOOL wantsDirectionsFirst = (include_polyline != 0 && transportType != MKDirectionsTransportTypeTransit);
        NSString *directionsError = nil;

        if (wantsDirectionsFirst) {
            MKDirectionsRequest *dirRequest = tp_build_directions_request(
                originCoord, destCoord, transportType
            );
            TPMapKitWaitBox *box = [[TPMapKitWaitBox alloc] init];
            dispatch_semaphore_t sem = dispatch_semaphore_create(0);

            MKDirections *directions = [[MKDirections alloc] initWithRequest:dirRequest];
            [directions calculateDirectionsWithCompletionHandler:^(MKDirectionsResponse * _Nullable response, NSError * _Nullable error) {
                if (error != nil) {
                    box.errorMessage = error.localizedDescription ?: @"MapKit directions unavailable";
                } else if (response != nil && response.routes.count > 0) {
                    MKRoute *route = response.routes.firstObject;
                    NSMutableDictionary *payload = [NSMutableDictionary dictionaryWithDictionary:@{
                        @"distance": @(route.distance),
                        @"duration": @(route.expectedTravelTime),
                    }];
                    NSString *polylineJson = tp_serialize_mkpolyline(route.polyline);
                    if (polylineJson != nil) {
                        payload[@"polyline"] = polylineJson;
                    }
                    box.payload = payload;
                } else {
                    box.errorMessage = @"No route found";
                }
                [box markDone];
                dispatch_semaphore_signal(sem);
            }];

            BOOL completed = tp_wait_until_done(box, sem, totalTimeout);
            if (!completed) {
                [directions cancel];
                if (error_out != NULL) *error_out = strdup("MapKit directions calculation timed out");
                return 2;
            }

            if ([box.payload isKindOfClass:[NSDictionary class]]) {
                NSDictionary *result = (NSDictionary *)box.payload;
                *distance_meters_out = [result[@"distance"] doubleValue];
                *duration_seconds_out = [result[@"duration"] doubleValue];
                if (polyline_json_out != NULL && [result[@"polyline"] isKindOfClass:[NSString class]]) {
                    *polyline_json_out = tp_strdup_nsstring((NSString *)result[@"polyline"]);
                }
                return 0;
            }

            directionsError = box.errorMessage;
        }

        double etaTimeout = totalTimeout - (CFAbsoluteTimeGetCurrent() - startTime);
        if (etaTimeout <= 0.05) {
            if (error_out != NULL) {
                *error_out = tp_strdup_nsstring(directionsError ?: @"MapKit route calculation timed out");
            }
            return wantsDirectionsFirst ? 3 : 2;
        }

        NSString *etaError = nil;

        // 1. Try lightweight ETA calculation (primary for Transit/non-polyline, or metrics fallback if directions failed).
        {
            MKDirectionsRequest *etaRequest = tp_build_directions_request(
                originCoord, destCoord, transportType
            );
            TPMapKitWaitBox *box = [[TPMapKitWaitBox alloc] init];
            dispatch_semaphore_t sem = dispatch_semaphore_create(0);

            MKDirections *directions = [[MKDirections alloc] initWithRequest:etaRequest];
            [directions calculateETAWithCompletionHandler:^(MKETAResponse * _Nullable response, NSError * _Nullable error) {
                if (error == nil && response != nil && response.distance > 0.0 && response.expectedTravelTime >= 0.0) {
                    box.payload = @{
                        @"distance": @(response.distance),
                        @"duration": @(response.expectedTravelTime),
                    };
                } else if (error != nil) {
                    box.errorMessage = error.localizedDescription ?: @"MapKit ETA unavailable";
                }
                [box markDone];
                dispatch_semaphore_signal(sem);
            }];

            BOOL completed = tp_wait_until_done(box, sem, etaTimeout);
            if (!completed) {
                [directions cancel];
                if (error_out != NULL) *error_out = strdup("MapKit route calculation timed out");
                return 2;
            }

            if ([box.payload isKindOfClass:[NSDictionary class]]) {
                NSDictionary *result = (NSDictionary *)box.payload;
                *distance_meters_out = [result[@"distance"] doubleValue];
                *duration_seconds_out = [result[@"duration"] doubleValue];
                return 0;
            }
            etaError = box.errorMessage;
        }

        // Stop here if Transit (no directions support) or if we already tried directions first.
        if (transportType == MKDirectionsTransportTypeTransit || wantsDirectionsFirst) {
            if (error_out != NULL) {
                *error_out = tp_strdup_nsstring(etaError ?: directionsError ?: @"MapKit route unavailable");
            }
            return 3;
        }

        // 2. Fall back to full directions calculation for Driving/Walking within remaining timeout budget.
        double remainingTimeout = totalTimeout - (CFAbsoluteTimeGetCurrent() - startTime);
        if (remainingTimeout <= 0.05) {
            if (error_out != NULL) *error_out = strdup("MapKit route calculation timed out");
            return 2;
        }

        {
            MKDirectionsRequest *dirRequest = tp_build_directions_request(
                originCoord, destCoord, transportType
            );
            TPMapKitWaitBox *box = [[TPMapKitWaitBox alloc] init];
            dispatch_semaphore_t sem = dispatch_semaphore_create(0);

            MKDirections *directions = [[MKDirections alloc] initWithRequest:dirRequest];
            [directions calculateDirectionsWithCompletionHandler:^(MKDirectionsResponse * _Nullable response, NSError * _Nullable error) {
                if (error != nil) {
                    box.errorMessage = error.localizedDescription ?: @"MapKit directions unavailable";
                } else if (response != nil && response.routes.count > 0) {
                    MKRoute *route = response.routes.firstObject;
                    NSMutableDictionary *payload = [NSMutableDictionary dictionaryWithDictionary:@{
                        @"distance": @(route.distance),
                        @"duration": @(route.expectedTravelTime),
                    }];
                    NSString *polylineJson = tp_serialize_mkpolyline(route.polyline);
                    if (polylineJson != nil) {
                        payload[@"polyline"] = polylineJson;
                    }
                    box.payload = payload;
                } else {
                    box.errorMessage = @"No route found";
                }
                [box markDone];
                dispatch_semaphore_signal(sem);
            }];

            BOOL completed = tp_wait_until_done(box, sem, remainingTimeout);
            if (!completed) {
                [directions cancel];
                if (error_out != NULL) *error_out = strdup("MapKit directions calculation timed out");
                return 2;
            }

            if ([box.payload isKindOfClass:[NSDictionary class]]) {
                NSDictionary *result = (NSDictionary *)box.payload;
                *distance_meters_out = [result[@"distance"] doubleValue];
                *duration_seconds_out = [result[@"duration"] doubleValue];
                if (polyline_json_out != NULL && [result[@"polyline"] isKindOfClass:[NSString class]]) {
                    *polyline_json_out = tp_strdup_nsstring((NSString *)result[@"polyline"]);
                }
                return 0;
            }

            if (error_out != NULL) {
                *error_out = tp_strdup_nsstring(box.errorMessage ?: @"MapKit route unavailable");
            }
            return 3;
        }
    }
}
